<?php

declare(strict_types=1);

namespace Lunarlight\Config\Tests;

use InvalidArgumentException;
use Lunarlight\Config\ConfigError;
use Lunarlight\Config\Dotenv;
use Lunarlight\Config\Format;
use Lunarlight\Config\Ini;
use Lunarlight\Config\IniValue;
use Lunarlight\Config\Internal\Lines;
use Lunarlight\Config\Limits;
use Lunarlight\Config\Marker;
use Lunarlight\Config\Path;
use Lunarlight\Config\Reason;
use Lunarlight\Config\Regions;
use Lunarlight\Tools\Dumps;
use Lunarlight\Yaml\Options as YamlOptions;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class ConfigTest extends TestCase
{
    /** @param callable(): mixed $edit */
    private static function refusal(callable $edit): ConfigError
    {
        try {
            $edit();
        } catch (ConfigError $error) {
            return $error;
        }
        throw new RuntimeException('it was not refused');
    }

    /** @param list<string> $path */
    private static function setRefused(Format $format, string $text, array $path): ConfigError
    {
        return self::refusal(static fn(): string => Path::set($format, $text, $path, 'x'));
    }

    public function testTheLimitsAreAMebibyteAHundredThousandLinesAndTheYamlDefaults(): void
    {
        $limits = new Limits();
        self::assertSame([1_048_576, 100_000], [$limits->mostBytes(), $limits->mostLines()]);
        self::assertEquals(new YamlOptions(), $limits->yamlOptions());
        $yaml = new YamlOptions(tags: true);
        $set = $limits->bytes(3)->lines(2)->yaml($yaml);
        self::assertSame([3, 2, $yaml], [$set->mostBytes(), $set->mostLines(), $set->yamlOptions()]);
        $plain = $set->yaml(new YamlOptions());
        self::assertSame([3, 2], [$plain->mostBytes(), $plain->mostLines()]);
        self::assertSame($yaml, $set->bytes(4)->lines(5)->yamlOptions());
        try {
            $limits->bytes(-1);
            self::fail('a negative bound is refused');
        } catch (InvalidArgumentException $error) {
            self::assertSame('a limit is a count, not -1', $error->getMessage());
        }
        $this->expectExceptionObject(new InvalidArgumentException('a limit is a count, not -2'));
        $limits->lines(-2);
    }

    public function testAnErrorSaysWhereTheFileIsTheReasonAndNothingWhereItIsNot(): void
    {
        $placed = self::refusal(static fn(): Dotenv => Dotenv::read("a=1\nb=2\n", new Limits()->lines(1)));
        self::assertSame(['too_many_lines', 4, 2, 1], [$placed->kind, $placed->at, $placed->textLine, $placed->limit]);
        self::assertSame('line 2: the file has more than 1 lines', $placed->getMessage());
        $large = self::refusal(static fn(): Ini => Ini::read('abc', new Limits()->bytes(2)));
        self::assertSame('line 1: the file is longer than 2 bytes', $large->getMessage());
        $asked = self::refusal(static fn(): Marker => new Marker(''));
        self::assertSame(['marks', null, null], [$asked->kind, $asked->at, $asked->textLine]);
        self::assertSame('the marks could be read as each other or as nothing', $asked->getMessage());
        $yaml = self::refusal(static fn(): ?string => Path::get(Format::Yaml, "a: 1\na: 2\n", ['a']));
        $said = [$yaml->kind, $yaml->reason, $yaml->at, $yaml->textLine];
        self::assertSame(['duplicate_key', Reason::Yaml, 5, 2], $said);
        self::assertSame('line 2: a mapping has a key twice', $yaml->getMessage());
        self::assertNotNull($yaml->getPrevious());
    }

    public function testEveryReasonSaysWhatItMeans(): void
    {
        $said = array_map(static fn(Reason $reason): string => $reason->says(3), Reason::cases());
        self::assertSame([
            'the file is longer than 3 bytes',
            'the file has more than 3 lines',
            'what is written into one line holds a line end',
            'the format cannot write the key or the section',
            'the format cannot name the path',
            'the marks could be read as each other or as nothing',
            "the region's body holds a line that starts as a mark",
            'the text is not UTF-8',
            'a list within a list has no place in an INI file',
            'a quote nothing closes would take the value written',
            'the YAML is refused',
        ], $said);
    }

    public function testAFileOfSettingsAnswersItsKeysAndShowsNothingOfWhatTheySay(): void
    {
        $file = Dotenv::read("A=1\nB=\"two\"\nA=3\n");
        self::assertSame(['A', 'B', 'A'], $file->keys());
        self::assertSame('3', $file->get('A')?->text());
        self::assertNull($file->get('C'));
        self::assertSame(['settings' => 3], $file->__debugInfo());
        self::assertSame(['bytes' => 3, 'refers' => false], $file->get('B')?->__debugInfo());
        self::assertStringNotContainsString('two', print_r($file, true) . Dumps::of($file));
        $ini = Ini::read("[hidden]\nk=secret\n");
        self::assertSame(['sections' => 1, 'settings' => 1], $ini->__debugInfo());
        self::assertSame(['hidden'], $ini->sections());
        self::assertSame(0, preg_match('/secret|hidden/', print_r($ini, true) . Dumps::of($ini)));
    }

    /**
     * A long run of `$` refers where its length is odd, as a short one does: the run is measured,
     * and no pattern that repeats `$$` runs out of PCRE's stack.
     */
    public function testALongRunOfDollarsRefersAsAShortOneDoes(): void
    {
        $run = str_repeat('$$', 40_000);
        $file = Dotenv::read("A={$run}\$HOME\nB={$run}HOME\nC=\"{$run}\$\$HOME\"\n");
        $first = $file->get('A');
        self::assertNotNull($first);
        self::assertTrue($first->refers);
        self::assertFalse($file->get('B')?->refers);
        self::assertFalse($file->get('C')?->refers);
        self::assertSame(str_repeat('$', 40_000) . '$HOME', $first->text());
    }

    public function testAnIniValueAnswersAsItsKindAndShowsNothingElse(): void
    {
        $ini = Ini::read("k=a, @Rect(1 2 3 4)\nb=@ByteArray(hunter2)\n");
        $list = $ini->get(null, 'k');
        self::assertSame('list', $list?->kind);
        [$text, $rect] = $list->items();
        self::assertSame(['a', [], []], [$text->said(), $text->items(), $text->numbers()]);
        self::assertSame([null, [1, 2, 3, 4]], [$rect->said(), $rect->numbers()]);
        self::assertSame([null, []], [$list->said(), $list->numbers()]);
        $bytes = $ini->get(null, 'b');
        self::assertSame(['bytes', 'hunter2'], [$bytes?->kind, $bytes?->said()]);
        self::assertSame(['kind' => 'bytes'], $bytes?->__debugInfo());
        self::assertStringNotContainsString('hunter2', print_r($bytes, true));
        $items = IniValue::list([IniValue::text('hunter2')]);
        self::assertStringNotContainsString('hunter2', Dumps::of($items) . Dumps::of($bytes));
        self::assertSame([[3, 4], [5, 6]], [IniValue::size(3, 4)->numbers(), IniValue::point(5, 6)->numbers()]);
        self::assertSame([null, []], [IniValue::invalid()->said(), IniValue::invalid()->items()]);
    }

    public function testAFileOfOursShowsHowLongItIsAndNotWhatItSays(): void
    {
        $marker = new Marker('# app wrote this; sha256 ');
        $ours = $marker->check($marker->mark("token: hunter2\n"));
        self::assertSame(['standing' => 'ours', 'bytes' => 15], $ours->__debugInfo());
        self::assertStringNotContainsString('hunter2', print_r($ours, true));
        $unmarked = $marker->check('token: hunter2');
        self::assertSame(['standing' => 'unmarked', 'bytes' => null], $unmarked->__debugInfo());
        self::assertNull($unmarked->rest());
    }

    public function testRegionsAnswerTheirMarks(): void
    {
        $regions = new Regions('# >>> ', '# <<< ', ' (ours)');
        self::assertSame('# >>> x (ours)', $regions->opening('x'));
        self::assertSame('# <<< x', $regions->closing('x'));
        self::assertSame('line_break', self::refusal(static fn(): string => $regions->put('', "a\nb", ''))->kind);
        self::assertSame('marks', self::refusal(static fn(): Regions => new Regions('a', 'b', "c\n"))->kind);
    }

    public function testAPathTheFormatHasNoPlaceForIsRefused(): void
    {
        foreach ([[Format::Dotenv, ['A', 'B']], [Format::Ini, []], [Format::Yaml, ['a', '']]] as [$format, $path]) {
            self::assertSame('path', self::refusal(static fn(): ?string => Path::get($format, '', $path))->kind);
        }
        self::assertSame('path', self::setRefused(Format::Ini, '', ['', 'a'])->kind);
        self::assertSame(['a'], Path::dotted('a'));
        self::assertNull(Path::get(Format::Yaml, "a: [1]\n", ['a', '9999999999999999999999']));
        self::assertSame("a: '2'\n", Path::set(Format::Yaml, "a: 1.5\n", ['a'], '2'));
        self::assertSame('flow', self::setRefused(Format::Yaml, '{a: 1}', ['b'])->kind);
        self::assertSame('syntax', self::setRefused(Format::Yaml, '[', ['b'])->kind);
    }

    public function testTakingOutEveryRegionInOnePassAnswersAsTakingThemOutOneByOne(): void
    {
        $regions = new Regions('> ', '< ');
        $pieces = ['> a', '> b', '< a', '< b', '', 'x', "\r"];
        $arrangements = [''];
        for ($round = 0; $round < 4; ++$round) {
            foreach ($arrangements as $text) {
                foreach ($pieces as $piece) {
                    $arrangements[] = "{$text}{$piece}\n";
                }
            }
            $arrangements = array_values(array_unique($arrangements));
        }
        foreach ($arrangements as $arrangement) {
            foreach ([$arrangement, rtrim($arrangement, "\n")] as $text) {
                // A first line no region holds keeps the line end a region is written with.
                $text = "top\n{$text}";
                $again = $text;
                while (($without = $regions->without($again, 'a')) !== null) {
                    $again = $without;
                }
                self::assertSame($regions->put($again, 'a', ''), $regions->put($text, 'a', ''), $text);
            }
        }
    }

    public function testAnIniFileOrWhatIsWrittenIntoOneThatIsNotUtf8IsRefused(): void
    {
        $read = self::refusal(static fn(): Ini => Ini::read("a=1\nb=\xff\xfe\n"));
        self::assertSame(['not_utf8', 6, 2], [$read->kind, $read->at, $read->textLine]);
        $substitute = mb_substitute_character();
        mb_substitute_character(0xFFFD);
        try {
            // A piece cut short of the replacement character's own bytes is placed where it starts.
            $cut = self::refusal(static fn(): Ini => Ini::read("a=\xEF\xBFa\n"));
            self::assertSame(['not_utf8', 2], [$cut->kind, $cut->at]);
        } finally {
            mb_substitute_character($substitute);
        }
        $ini = Ini::read("a=1\n");
        foreach ([
            static fn() => $ini->set(null, "k\xff", 'v'),
            static fn() => $ini->set("s\xff", 'k', 'v'),
            static fn() => $ini->set("\xA9", "k\xC3", 'v'),
            static fn() => $ini->set(null, 'k', "\xc3"),
            static fn() => $ini->setValue(null, 'k', IniValue::list([IniValue::kept("\xff")])),
        ] as $set) {
            $refused = self::refusal($set);
            self::assertSame(['not_utf8', null], [$refused->kind, $refused->at]);
        }
        $ini->setValue(null, 'k', IniValue::bytes("\xff"));
        self::assertSame("a=1\nk=@ByteArray(\\xff)\n", $ini->text());
    }

    public function testAGeometryHoldsWhatThirtyTwoBitsHold(): void
    {
        self::assertSame([2_147_483_647, -2_147_483_648], IniValue::point(2_147_483_647, -2_147_483_648)->numbers());
        foreach ([
            static fn(): IniValue => IniValue::rect(0, 0, 0, 2_147_483_648),
            static fn(): IniValue => IniValue::size(-2_147_483_649, 0),
            static fn(): IniValue => IniValue::point(0, PHP_INT_MAX),
        ] as $made) {
            try {
                $made();
                self::fail('it was made');
            } catch (InvalidArgumentException $error) {
                self::assertSame('a number of a geometry is held in 32 bits', $error->getMessage());
            }
        }
    }

    public function testWhiteSpaceIsTrimmedAsRustTrimsIt(): void
    {
        // A text with white space inside it first, which a loop that goes on past its edge stops at.
        foreach ([
            'a b' => 'a b',
            '' => '',
            'a' => 'a',
            "\u{3000} a b \f\u{85}" => 'a b',
            " \t\n" => '',
            "\u{FEFF}x\u{FEFF}" => "\u{FEFF}x\u{FEFF}",
            "  ab  " => 'ab',
            "\xFF " => "\xFF ",
        ] as $text => $trimmed) {
            self::assertSame($trimmed, Lines::trimmed($text), bin2hex($text));
        }
    }
}
