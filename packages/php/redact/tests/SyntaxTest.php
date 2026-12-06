<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Internal\Extension;
use Lunarlight\Redact\Internal\Syntax;
use Lunarlight\Redact\InvalidRule;
use Lunarlight\Redact\Shape;
use PHPUnit\Framework\TestCase;

/** A caller's pattern, read as every engine reads it, or refused. */
final class SyntaxTest extends TestCase
{
    public function testEveryByteIsWrittenAsAClassOfItsOwn(): void
    {
        self::assertSame('[\x61][\x62]', Syntax::written('x', 'ab'));
        self::assertSame('[\x3C][\x7E]', Syntax::written('x', '\<\x7e'));
        self::assertSame('[\x09][\x0A][\x0B][\x0C][\x0D]', Syntax::written('x', '\t\n\v\f\r'));
    }

    public function testClassesAreWrittenAsTheirRuns(): void
    {
        foreach ([
            '\d' => '[\x30-\x39]',
            '\w' => '[\x30-\x39\x41-\x5A\x5F\x61-\x7A]',
            '\s' => '[\x09-\x0D\x20]',
            '.' => '[\x00-\x09\x0B-\xFF]',
            '[a-cx]' => '[\x61-\x63\x78]',
            '[^a]' => '[\x00-\x60\x62-\xFF]',
            '[^\x00-\xff]' => '[^\x00-\xFF]',
            '[\xff]' => '[\xFF]',
            '[\x00\x02]' => '[\x00\x02]',
            '[a-]' => '[\x2D\x61]',
            '[\d-a]' => '[\x2D\x30-\x39\x61]',
            '[!--]' => '[\x21-\x2D]',
            '[a-a]' => '[\x61]',
        ] as $pattern => $written) {
            self::assertSame($written, Syntax::written('x', $pattern), $pattern);
        }
    }

    public function testACharacterOfSeveralBytesIsOneThingToRepeat(): void
    {
        self::assertSame('(?:\xC3\xA9)+', Syntax::written('x', "\u{E9}+"));
        self::assertSame('(?:\xE2\x82\xAC)(?:\xF0\x9F\x94\x92)', Syntax::written('x', "\u{20AC}\u{1F512}"));
    }

    public function testOnlyTheFirstGroupCaptures(): void
    {
        self::assertSame('([\x61])(?:[\x62])(?:(?:[\x63]))', Syntax::written('x', '(a)(?:b)((c))'));
        self::assertSame('(?:[\x61])([\x62])', Syntax::written('x', '(?:a)(b)'));
    }

    public function testCountsAreWrittenByTheirValue(): void
    {
        self::assertSame(
            '[\x61]*[\x62]+?[\x63]?[\x64]{2}[\x65]{1,}[\x66]{1,3}?[\x67]{3}[\x68]??',
            Syntax::written('x', 'a*b+?c?d{02}e{1,}f{1,03}?g{3,3}h??'),
        );
    }

    public function testAnchorsAndAlternativesStay(): void
    {
        self::assertSame('^[\x61]|[\x62]$|', Syntax::written('x', '^a|b$|'));
        self::assertSame('', Syntax::written('x', ''));
        self::assertSame('[\x5D][\x7D]', Syntax::written('x', ']}'));
    }

    public function testWhatOtherEnginesReadOtherwiseIsRefused(): void
    {
        foreach ([
            '(?i)a', '(?=a)', '(?!a)', '(?<=a)', '(?<!a)', '(?<name>a)', '(?P<name>a)', '(a)\1', '\b',
            '\B', '\D', '\W', '\S', '\x{41}', '\x4', '\0', '\101', '\q', "\\\u{E9}", '\\', '[[a]]', '[a[b]',
            '[a&&b]', '[a--b]', '[--]', '[a~~b]', '[[:alpha:]]', "[\u{E9}]", '[a', '[', '[]', '[^]', '[b-a]',
            '[a-\d]', "[a-\u{E9}]", '[a-', '^*', '$+', 'a**', 'a+*', 'a?+', 'a{2}{3}', 'a{,3}', 'a{3,2}', '{',
            'a{', 'a{1', 'a{1,', 'a{x}', '*a', 'a|*', '(', '(a', ')', 'a)', "\xFF", "a\xC3",
        ] as $pattern) {
            try {
                Syntax::written('ours', $pattern);
                self::fail("{$pattern} is read");
            } catch (InvalidRule $refused) {
                self::assertSame('pattern', $refused->kind);
                self::assertStringStartsWith('the pattern of the shape ours cannot be read: ', $refused->getMessage());
            }
        }
    }

    public function testARefusalSaysWhere(): void
    {
        foreach ([
            'ab(' => 'unclosed group at 3',
            'a)' => 'unopened group at 1',
            '\q' => 'an escape that is not known at 0',
            "[\u{E9}]" => 'a character that is not ASCII at 1',
            '[a' => 'a class that is empty, unclosed or read differently elsewhere at 2',
            '[b-a]' => 'a range that goes nowhere at 4',
            '*' => 'there is nothing to repeat at 0',
            'a{1,0}' => 'the most is fewer than the least at 6',
            "a\xFF" => 'it is not UTF-8 at 0',
        ] as $pattern => $reason) {
            self::assertSame($reason, self::refused($pattern), $pattern);
        }
    }

    public function testGroupsGoAHundredDeepAndNoDeeper(): void
    {
        $deep = static fn(int $depth): string => str_repeat('(?:', $depth) . 'a' . str_repeat(')', $depth);
        $deepest = str_repeat('(?:', 100) . '[\x61]' . str_repeat(')', 100);
        self::assertSame($deepest, Syntax::written('x', $deep(Syntax::DEEPEST)));
        self::assertSame('it is too deep at 303', self::refused($deep(Syntax::DEEPEST + 1)));
        // Side by side they are no deeper than one.
        self::assertSame(str_repeat('(?:[\x61])', 101), Syntax::written('x', str_repeat('(?:a)', 101)));
    }

    public function testEachPartMakesItsSteps(): void
    {
        foreach ([
            ['', 0], ['a', 1], ["\u{E9}", 2], ["\u{20AC}", 3], ["\u{1F512}", 4], ['^$', 2], ['[abc]', 1],
            ['(a)', 4], ['(?:a)', 2], ['(?:a|b)', 4], ['(?:||)', 3], ['(?:a)(b)(c)', 8], ['a*', 2], ['a*?', 2],
            ['a+', 4], ['a?', 3], ['a??', 3], ['a{3}', 6], ['a{3,}', 8], ['a{3,5}', 12], ['a{0}', 1],
            ['(?:ab){0}', 3], ['(?:ab){2,3}', 13],
            ['(a){2}', 10],
        ] as [$pattern, $steps]) {
            $most = self::withSteps($pattern, $steps, Syntax::MOST);
            self::assertTrue(str_starts_with(Syntax::written('x', $most), Syntax::written('x', $pattern)), $pattern);
            $more = self::withSteps($pattern, $steps, Syntax::MOST + 1);
            self::assertStringStartsWith('it is too long', self::refused($more), $pattern);
        }
    }

    public function testACountAboveTheMostIsTooLongWhateverItIsOf(): void
    {
        foreach ([
            'a{1801}', 'a{0,1801}', 'a{1801,}', 'a{99999999999999999999999999}', 'a{0,99999999999999999999999999}',
            '(?:a{900}){3}', 'a{1800}', 'a{0,1800}', '(?:a{0}){1800}', '(?:){0,1800}',
        ] as $pattern) {
            self::assertStringStartsWith('it is too long', self::refused($pattern), $pattern);
        }
    }

    public function testWhatIsReadAtItsLongestPcreCompiles(): void
    {
        // A class is the most PCRE holds for a step, and nothing it holds costs no step.
        foreach (['.', '[ab]{0}', '(?:[ab]){0}', '|', '(?:)', '[^a]?'] as $part) {
            [$read, $refused] = [0, Syntax::MOST];
            while ($refused - $read > 1) {
                $half = intdiv($read + $refused, 2);
                self::reads(str_repeat($part, $half)) ? $read = $half : $refused = $half;
            }
            self::assertSame([], self::own('x', str_repeat($part, $read))->found(''), $part);
        }
    }

    public function testAPatternMeansWhatItMeansToEveryEngine(): void
    {
        $found = static fn(string $pattern, string $text): array => array_map(
            static fn(array $found): string => substr($text, $found[0], $found[1] - $found[0]),
            self::own('x', $pattern)->found($text),
        );
        self::assertSame(['<b>'], $found('\<\w+\>', 'a <b> c'));
        self::assertSame(["\u{E9}\u{E9}"], $found("\u{E9}+", "a\u{E9}\u{E9}a"));
        self::assertSame(["\x0B"], $found('\v', "\n\x0B\x0C\r\u{85}"));
        self::assertSame(['!,-'], $found('[!--]+', 'a!,-.b'));
        self::assertSame(['a'], $found('x(a)(b)', 'xab'));
        self::assertSame(['b'], $found('[^\x00-\xff]|b', 'abc'));
        self::assertSame(['a'], $found('(?:^)*a', 'a'));
    }

    public function testAProofIsReadAsAPatternIs(): void
    {
        try {
            new Shape('ours', 'a', '(?i)a');
            self::fail('the proof is read');
        } catch (InvalidRule $refused) {
            self::assertSame('pattern', $refused->kind);
        }
        self::assertSame([], self::own('ours', 'a.', '\<')->found('ab'));
        self::assertSame([[0, 2]], self::own('ours', 'a.', '\<')->found('a<'));
    }

    /** The whole pattern, with `pattern` and as many steps after it as make `total`. */
    /** A shape the package's own code reads, which is the code these tests are of. */
    private static function own(string $name, string $pattern, ?string $proof = null): Shape
    {
        return Extension::without(static fn(): Shape => new Shape($name, $pattern, $proof));
    }

    private static function withSteps(string $pattern, int $steps, int $total): string
    {
        $rest = $total - 2 - $steps;

        return $pattern . 'x{' . intdiv($rest, 2) . '}' . str_repeat('x', $rest % 2);
    }

    private static function reads(string $pattern): bool
    {
        try {
            Syntax::written('x', $pattern);

            return true;
        } catch (InvalidRule) {
            return false;
        }
    }

    private static function refused(string $pattern): string
    {
        try {
            Syntax::written('x', $pattern);
        } catch (InvalidRule $refused) {
            return substr($refused->getMessage(), \strlen('the pattern of the shape x cannot be read: '));
        }
        self::fail("{$pattern} is read");
    }
}
