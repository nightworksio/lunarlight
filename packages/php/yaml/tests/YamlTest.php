<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Tests;

use InvalidArgumentException;
use Lunarlight\Yaml\Document;
use Lunarlight\Yaml\Edit;
use Lunarlight\Yaml\Key;
use Lunarlight\Yaml\Limits;
use Lunarlight\Yaml\Mapping;
use Lunarlight\Yaml\Node;
use Lunarlight\Yaml\Options;
use Lunarlight\Yaml\Reason;
use Lunarlight\Yaml\Sequence;
use Lunarlight\Yaml\Yaml;
use Lunarlight\Yaml\YamlError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use SensitiveParameter;

final class YamlTest extends TestCase
{
    private const string TEXT = "name: deploy\non: push\nretries: 3\nratio: 0.5\nflag: true\nnone: ~\n"
        . "env: &env {REGION: eu}\njobs:\n  - env: *env\n";

    private static function root(): Node
    {
        return Yaml::read(self::TEXT)->root();
    }

    /** The error `text` is refused with. */
    private static function refusal(#[SensitiveParameter] string $text, Options $options = new Options()): YamlError
    {
        try {
            Yaml::read($text, $options);
        } catch (YamlError $error) {
            return $error;
        }
        throw new RuntimeException('the text was read');
    }

    /** The default options, reading at most `bytes` bytes. */
    private static function bytes(int $bytes): Options
    {
        return new Options()->limits(new Limits()->bytes($bytes));
    }

    /** The default options, reading at most `depth` deep. */
    private static function depth(int $depth): Options
    {
        return new Options()->limits(new Limits()->depth($depth));
    }

    public function testADocumentHoldsItsValuesAnAliasWritingNone(): void
    {
        $document = Yaml::read(self::TEXT);
        self::assertCount(11, $document);
        self::assertSame('mapping', $document->root()->kind);
        self::assertSame(0, $document->root()->at);
    }

    public function testEachScalarIsWhatTheCoreSchemaSaysItIs(): void
    {
        $root = self::root();
        self::assertSame('deploy', $root->get('name')?->asString());
        self::assertSame('push', $root->get('on')?->asString());
        self::assertSame(3, $root->get('retries')?->asInt());
        self::assertSame(0.5, $root->get('ratio')?->asFloat());
        self::assertTrue($root->get('flag')?->asBool());
        $none = $root->get('none');
        self::assertNotNull($none);
        self::assertTrue($none->isNull());
        self::assertNull($none->value());
    }

    public function testAScalarAskedAsAnotherKindIsNothing(): void
    {
        $root = self::root();
        $retries = $root->get('retries');
        self::assertNotNull($retries);
        self::assertNull($retries->asFloat());
        self::assertNull($retries->asString());
        self::assertNull($retries->asBool());
        self::assertFalse($retries->isNull());
        self::assertNull($root->get('ratio')?->asInt());
        self::assertNull($retries->get('a'));
        self::assertNull($retries->item(0));
    }

    public function testAnAliasIsTheValueItNamesWhereItsAnchorIs(): void
    {
        $root = self::root();
        $env = $root->get('jobs')?->item(0)?->get('env');
        self::assertNotNull($env);
        self::assertSame('eu', $env->get('REGION')?->asString());
        self::assertSame($root->get('env')?->at, $env->at);
        self::assertSame(strpos(self::TEXT, '&env'), $env->at);
    }

    public function testASequenceIsWalked(): void
    {
        $root = self::root();
        $jobs = $root->get('jobs')?->value();
        self::assertInstanceOf(Sequence::class, $jobs);
        self::assertCount(1, $jobs);
        self::assertSame(['mapping'], array_map(static fn(Node $item): string => $item->kind, $jobs->items()));
        self::assertSame('mapping', $jobs->get(0)?->kind);
        self::assertNull($jobs->get(1));
        self::assertNull($root->get('jobs')?->item(1));
    }

    public function testAMappingIsWalkedEachKeyWithWhereItStarts(): void
    {
        $root = self::root();
        $mapping = $root->value();
        self::assertInstanceOf(Mapping::class, $mapping);
        self::assertCount(8, $mapping);
        [$key, $value] = $mapping->members()[0];
        self::assertInstanceOf(Key::class, $key);
        self::assertSame('name', $key->name());
        self::assertSame(0, $key->at);
        self::assertSame('deploy', $value->asString());
        self::assertNull($mapping->get('missing'));
        self::assertNull($root->item(0));
    }

    public function testAMappingFindsEachKeyAndKeepsTheOrderTheyAreWritten(): void
    {
        // Keys an array holds by number, written among others.
        $names = ['b', '1', '', '01', '-1', 'a', '0'];
        $text = implode('', array_map(
            static fn(string $name, int $n): string => "'{$name}': {$n}\n",
            $names,
            array_keys($names),
        ));
        $mapping = Yaml::read($text)->root()->value();
        self::assertInstanceOf(Mapping::class, $mapping);
        foreach ($names as $n => $name) {
            self::assertSame($n, $mapping->get($name)?->asInt(), $name);
        }
        self::assertNull($mapping->get('2'));
        $written = array_map(static fn(array $member): string => $member[0]->name(), $mapping->members());
        self::assertSame($names, $written);
        self::assertSame(Reason::DuplicateKey, self::refusal("1: a\n'1': b\n")->reason);
    }

    public function testAMappingFindsEachKeyWithoutReadingTheKeysBeforeIt(): void
    {
        // The fastest of a few rounds of asking a mapping of `size` keys for each of them.
        $lookups = static function (int $size): float {
            $names = array_map(static fn(int $n): string => "k{$n}", range(0, $size - 1));
            $text = implode('', array_map(static fn(string $name): string => "{$name}: 1\n", $names));
            $root = Yaml::read($text, new Options()->values(100_000))->root();
            $fastest = INF;
            for ($round = 0; $round < 5; $round++) {
                $started = hrtime(true);
                foreach ($names as $name) {
                    $root->get($name);
                }
                $fastest = min($fastest, hrtime(true) - $started);
            }

            return $fastest;
        };
        // Eight times the keys take eight times as long found by key, and sixty-four times as long
        // reading the keys in order; a ratio says so on a runner of any speed.
        self::assertLessThan(24, $lookups(8_000) / $lookups(1_000));
    }

    public function testNothingShowsWhatItSays(): void
    {
        $document = Yaml::read(self::TEXT);
        $root = $document->root();
        $mapping = $root->value();
        self::assertInstanceOf(Mapping::class, $mapping);
        $shown = [
            $document,
            $root,
            $root->get('jobs')?->item(0),
            $mapping,
            $root->get('jobs')?->value(),
            $mapping->members()[0][0],
        ];
        foreach ($shown as $one) {
            ob_start();
            var_dump($one, (array) $one);
            $dumped = (string) ob_get_clean();
            foreach ([$dumped, print_r($one, true), var_export($one, true), json_encode($one)] as $dump) {
                self::assertDoesNotMatchRegularExpression('/deploy|push|eu|"name"/', (string) $dump);
            }
        }
        self::assertSame(['values' => 11], $document->__debugInfo());
        self::assertSame(['kind' => 'mapping', 'at' => 0], $root->__debugInfo());
        self::assertSame(['members' => 8], $mapping->__debugInfo());
        $jobs = $root->get('jobs')?->value();
        self::assertInstanceOf(Sequence::class, $jobs);
        self::assertSame(['items' => 1], $jobs->__debugInfo());
        self::assertSame(['at' => 0, 'name_bytes' => 4], $mapping->members()[0][0]->__debugInfo());
    }

    public function testAStreamIsEveryDocumentAndNoneForCommentsAlone(): void
    {
        self::assertSame(
            ['a', 'b'],
            array_map(
                static fn(Document $document): ?string => $document->root()->asString(),
                Yaml::readAll("a\n---\nb\n"),
            ),
        );
        self::assertSame([], Yaml::readAll("# nothing\n"));
    }

    public function testARefusalNamesItsKindItsByteAndItsLineAndQuotesNothing(): void
    {
        $error = self::refusal("a: 1\r\nsecret: 2\r\nsecret: 3\n");
        self::assertSame(Reason::DuplicateKey, $error->reason);
        self::assertSame('duplicate_key', $error->kind);
        self::assertSame(17, $error->at);
        self::assertSame(3, $error->textLine);
        self::assertNull($error->limit);
        self::assertSame('line 3: a mapping has a key twice', $error->getMessage());
        self::assertStringNotContainsString('secret', (string) $error);
    }

    /**
     * Only a flow node may follow a tab after `:`, so an entry there is refused where it starts,
     * before the key on the line above it is.
     */
    public function testAnEntryAfterATabAndAColonIsRefusedWhereItStarts(): void
    {
        $error = self::refusal("[a\n:\t- b]");
        self::assertSame(Reason::Syntax, $error->reason);
        self::assertSame(5, $error->at);
        self::assertSame(2, $error->textLine);
    }

    public function testACarriageReturnAloneEndsALineAndOneBeforeALineFeedDoesNot(): void
    {
        self::assertSame(2, self::refusal("a: 1\rb: !!str c")->textLine);
        self::assertSame(2, self::refusal("a: 1\r\nb: !!str c")->textLine);
        self::assertSame(1, new YamlError(Reason::Syntax, "a\r\nb", 2)->textLine);
        self::assertSame(2, new YamlError(Reason::Syntax, "a\r\nb", 3)->textLine);
        self::assertSame(2, new YamlError(Reason::Syntax, "a\rb", 2)->textLine);
    }

    /** @return iterable<string, array{string, Options, string}> */
    public static function meanings(): iterable
    {
        $none = new Options();
        yield 'syntax' => ['[', $none, 'line 1: the text is not YAML'];
        yield 'empty' => ['', $none, 'line 1: the text holds no document'];
        yield 'documents' => ["a\n--- b", $none, 'line 2: the text holds more than one document'];
        yield 'tag' => ['!!str a', $none, 'line 1: a value is written with a tag'];
        yield 'merge_key' => ['<<: a', $none, 'line 1: a mapping has a merge key'];
        yield 'key' => ['[a]: b', $none, 'line 1: a key is not a scalar'];
        yield 'alias' => ['&a [*a]', $none, 'line 1: an alias names the value it is inside'];
        yield 'overflow' => ['99999999999999999999', $none, 'line 1: an integer is larger than 64 bits hold'];
        yield 'too_large' => ['abc', self::bytes(2), 'line 1: the text is longer than 2 bytes'];
        yield 'too_deep' => [
            '[[1]]', self::depth(1), 'line 1: the text nests deeper than 1 once its aliases are expanded',
        ];
        yield 'too_many' => [
            '[1]', $none->values(1), 'line 1: the text holds more than 1 values once its aliases are expanded',
        ];
        yield 'too_long' => [
            '[&a abcdefgh, *a, *a]', self::bytes(21),
            'line 1: the values say more than 21 bytes once the aliases are expanded',
        ];
    }

    #[DataProvider('meanings')]
    public function testEachKindSaysWhatItMeans(string $text, Options $options, string $message): void
    {
        self::assertSame($message, self::refusal($text, $options)->getMessage());
    }

    public function testARefusalCarriesTheLimitATextPassed(): void
    {
        self::assertSame(2, self::refusal('abc', self::bytes(2))->limit);
        self::assertSame(1, self::refusal('[[1]]', self::depth(1))->limit);
        self::assertSame(1, self::refusal('[1]', new Options()->values(1))->limit);
    }

    public function testATextThatIsNotUtf8IsRefusedAtItsFirstStrayByte(): void
    {
        $error = self::refusal("a: b\nc: \xC3\x28");
        self::assertSame('syntax', $error->kind);
        self::assertSame(8, $error->at);
        self::assertSame(2, $error->textLine);
        self::assertSame('too_large', self::refusal("\xFF\xFF\xFF", self::bytes(2))->kind);
    }

    public function testAValueIsPlacedByBytesPastCharactersOfEveryWidth(): void
    {
        self::assertSame(16, Yaml::read('[é, €, 😀, x]')->root()->item(3)?->at);
    }

    /** @return iterable<string, array{string, mixed}> */
    public static function plain(): iterable
    {
        yield 'seventeen, every digit read' => ['017', 17];
        yield 'an octal' => ['0o17', 15];
        yield 'the largest octal' => ['0o777777777777777777777', PHP_INT_MAX];
        yield 'a hexadecimal' => ['0x1F', 31];
        yield 'the largest hexadecimal' => ['0x007fffffffffffffff', PHP_INT_MAX];
        yield 'the largest integer' => ['+9223372036854775807', PHP_INT_MAX];
        yield 'the least integer' => ['-9223372036854775808', PHP_INT_MIN];
        yield 'the least integer after zeros' => ['-0009223372036854775808', PHP_INT_MIN];
        yield 'the largest octal after zeros' => ['0o000777777777777777777777', PHP_INT_MAX];
        yield 'a float past every double' => ['1e999', INF];
        yield 'a negative infinity' => ['-.Inf', -INF];
        yield 'a float without its integer' => ['-.5', -0.5];
        yield 'a negative zero' => ['-0.0', -0.0];
        yield 'a word of YAML 1.1' => ['yes', 'yes'];
        yield 'a sign alone' => ['+', '+'];
        yield 'a signed hexadecimal' => ['-0x1f', '-0x1f'];
        yield 'a number with an underscore' => ['1_000', '1_000'];
    }

    #[DataProvider('plain')]
    public function testAPlainScalarIsWhatTheCoreSchemaSpells(string $text, mixed $value): void
    {
        self::assertSame($value, Yaml::read($text)->root()->value());
    }

    public function testNotANumberIsAFloat(): void
    {
        self::assertNan(Yaml::read('.NaN')->root()->asFloat() ?? 0.0);
    }

    /** @return iterable<string, array{string}> */
    public static function overflows(): iterable
    {
        yield 'an octal of 64 bits' => ['0o1000000000000000000000'];
        yield 'a hexadecimal of 64 bits' => ['0x8000000000000000'];
        yield 'a hexadecimal of 68 bits' => ['0x10000000000000000'];
        yield 'one past the largest integer' => ['9223372036854775808'];
        yield 'one past the least integer' => ['-9223372036854775809'];
        yield 'twenty digits' => ['10000000000000000000'];
    }

    #[DataProvider('overflows')]
    public function testAnIntegerSixtyFourBitsDoNotHoldIsRefused(string $text): void
    {
        self::assertSame('overflow', self::refusal($text)->kind);
    }

    public function testAQuotedScalarIsText(): void
    {
        self::assertSame('1', Yaml::read("'1'")->root()->value());
        self::assertSame('true', Yaml::read('"true"')->root()->value());
    }

    public function testTheLimitsAreAMebibyte64DeepAndAHundredThousandValues(): void
    {
        $options = new Options();
        $limits = $options->limits;
        self::assertSame([1_048_576, 64, 100_000], [$limits->mostBytes(), $limits->mostDepth(), $options->values]);
        self::assertSame([Limits::BYTES, Limits::DEPTH], [$limits->mostBytes(), $limits->mostDepth()]);
        self::assertFalse($options->tags);
    }

    public function testEachSetterChangesItsOwnBoundAndNoOther(): void
    {
        $limits = new Limits()->bytes(10);
        self::assertSame([10, 64], [$limits->mostBytes(), $limits->mostDepth()]);
        $limits = $limits->depth(2);
        self::assertSame([10, 2], [$limits->mostBytes(), $limits->mostDepth()]);
        $options = new Options()->limits($limits);
        self::assertEquals([$limits, 100_000, false], [$options->limits, $options->values, $options->tags]);
        $options = $options->values(7)->tags(true);
        self::assertEquals([$limits, 7, true], [$options->limits, $options->values, $options->tags]);
        self::assertFalse($options->tags(false)->tags);
    }

    /** @return iterable<string, array{callable(): mixed, string}> */
    public static function negative(): iterable
    {
        yield 'bytes' => [static fn(): Limits => new Limits()->bytes(-1), '-1 bytes, 64 deep'];
        yield 'depth' => [static fn(): Limits => new Limits()->depth(-1), '1048576 bytes, -1 deep'];
        yield 'values' => [static fn(): Options => new Options()->values(-1), '-1 values'];
    }

    /** @param callable(): mixed $bounds */
    #[DataProvider('negative')]
    public function testANegativeLimitIsRefused(callable $bounds, string $said): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage("limits are not negative: {$said}");
        $bounds();
    }

    public function testALimitOfNothingIsALimit(): void
    {
        self::assertSame('too_large', self::refusal('a', self::bytes(0))->kind);
        self::assertSame('too_many', self::refusal('a', new Options()->values(0))->kind);
        self::assertSame('a', Yaml::read('a', self::depth(0))->root()->asString());
        self::assertSame('too_deep', self::refusal('[]', self::depth(0))->kind);
    }

    public function testATaggedScalarIsTextKeptWithItsTagWhereTagsAreTaken(): void
    {
        $tags = new Options()->tags(true);
        $root = Yaml::read("db: !secret db_password\nport: !!int 5\nb: !f &m q\nlist: [!a b]\n", $tags)->root();
        self::assertSame(['!secret', 'db_password'], [$root->get('db')?->tag, $root->get('db')?->value()]);
        self::assertSame(['!!int', '5'], [$root->get('port')?->tag, $root->get('port')?->value()]);
        self::assertSame('!f', $root->get('b')?->tag);
        self::assertNull($root->tag);
        self::assertFalse(new Options()->tags);
        self::assertSame('tag', self::refusal('a: !secret b')->kind);
        self::assertSame('tag', self::refusal('a: !s [1]', $tags)->kind);
        self::assertSame('!t', \Lunarlight\Yaml\Internal\Reading::writtenTag("&a\n  !t x", 0));
        self::assertSame('!<open', \Lunarlight\Yaml\Internal\Reading::writtenTag('!<open', 0));
        self::assertNull(\Lunarlight\Yaml\Internal\Reading::writtenTag('&a x', 0));
    }

    public function testATaggedScalarIsSetWithoutItsTag(): void
    {
        $tags = new Options()->tags(true);
        $text = "db: !secret 'x'\nempty: !e\n";
        self::assertSame("db: 'hunter2'\nempty: !e\n", Edit::set($text, ['db'], 'hunter2', $tags));
        self::assertSame("db: !secret 'x'\nempty: 1\n", Edit::set($text, ['empty'], 1, $tags));
    }
}
