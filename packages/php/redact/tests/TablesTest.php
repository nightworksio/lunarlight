<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Checksum;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\Internal\Fields;
use Lunarlight\Redact\Internal\Flags;
use Lunarlight\Redact\Internal\KeyLines;
use Lunarlight\Redact\Internal\KeySets;
use Lunarlight\Redact\Internal\Meaning;
use Lunarlight\Redact\Internal\Scan;
use Lunarlight\Redact\Internal\Words;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Shape;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** Every pattern and every list of words is the Rust crate's table, so the two cannot drift. */
final class TablesTest extends TestCase
{
    /** @return iterable<string, array{string, mixed}> */
    public static function constants(): iterable
    {
        yield 'credentials' => ['CREDENTIALS', KeySets::CREDENTIALS];
        yield 'endings' => ['CREDENTIAL_ENDINGS', KeySets::CREDENTIAL_ENDINGS];
        yield 'last words' => ['CREDENTIAL_LAST_WORDS', KeySets::CREDENTIAL_LAST_WORDS];
        yield 'private content' => ['PRIVATE_CONTENT', KeySets::PRIVATE_CONTENT];
        yield 'results' => ['RESULTS', explode('|', Meaning::RESULTS)];
        yield 'units' => ['UNITS', explode('|', Meaning::UNITS)];
        yield 'accounts' => ['ACCOUNTS', explode('|', Meaning::ACCOUNTS)];
        yield 'look' => ['LOOK', Scan::LOOK];
        yield 'nested' => ['NESTED', Fields::NESTED];
        yield 'place' => ['PLACE', Words::PLACE];
        yield 'next' => ['NEXT', Fields::NEXT];
        yield 'below' => ['BELOW', Fields::BELOW];
        yield 'about' => ['ABOUT', Words::ABOUT];
        yield 'one word' => ['ONE_WORD', Fields::ONE_WORD];
        yield 'words' => ['WORDS', Fields::WORDS];
        yield 'shortest key' => ['SHORTEST_KEY', Fields::SHORTEST_KEY];
        yield 'shortest password' => ['SHORTEST_PASSWORD', Words::SHORTEST_PASSWORD];
        yield 'longest name' => ['LONGEST_NAME', Words::LONGEST_NAME];
        yield 'source ends' => ['SOURCE_ENDS', Fields::SOURCE_ENDS];
        yield 'source' => ['SOURCE', Fields::SOURCE];
        yield 'logins' => ['LOGINS', Flags::LOGINS];
        yield 'databases' => ['DATABASES', Flags::DATABASES];
        yield 'between' => ['BETWEEN', Flags::BETWEEN];
        yield 'private key' => ['NAME', KeyLines::NAME];
        yield 'edge' => ['PATTERN', KeyLines::PATTERN];
        yield 'within' => ['WITHIN', self::plain(KeyLines::WITHIN)];
        yield 'header' => ['HEADER', KeyLines::HEADER];
        yield 'body' => ['BODY', self::plain(KeyLines::BODY)];
        yield 'full' => ['FULL', KeyLines::FULL];
        yield 'body start' => ['BODY_START', self::plain(KeyLines::BODY_START)];
        yield 'run' => ['RUN', KeyLines::RUN];
        yield 'random' => ['RANDOM', Shape::RANDOM];
        yield 'readings' => ['READINGS', 8];
        yield 'layers' => ['MOST_LAYERS', Gate::MOST_LAYERS];
        yield 'longest edge' => ['LONGEST_EDGE', KeyLines::LONGEST_EDGE];
        yield 'longest line' => ['LONGEST', Redactor::LONGEST_LINE];
        yield 'iban lengths' => ['IBAN_LENGTHS', Checksum::IBAN_LENGTHS];
    }

    #[DataProvider('constants')]
    public function testTheConstantIsTheRustOne(string $name, mixed $expected): void
    {
        self::assertSame($expected, Tables::of('redact')[$name] ?? null);
    }

    /**
     * Each shape that ships, as its name, its pattern, the pattern a match must also hold and the
     * checksum it must hold to.
     */
    public function testTheShapesAreTheRustOnes(): void
    {
        $shapes = array_map(
            static fn(array $shape): array => [
                $shape[0],
                self::plain($shape[1]),
                $shape[2] === null ? null : self::plain($shape[2]),
                $shape[3]?->value,
            ],
            Shape::STANDARD,
        );

        self::assertSame($shapes, Tables::of('redact')['SHAPES'] ?? null);
    }

    /** The JWT shape is the one rule the Rust crate of secrets writes, which every reader holds to. */
    public function testTheJwtShapeIsTheSecretCratesRule(): void
    {
        $jwt = array_values(array_filter(Shape::STANDARD, static fn(array $shape): bool => $shape[0] === 'jwt'));
        self::assertSame([['jwt', Tables::of('secret')['JWT'] ?? null, null, null]], $jwt);
    }

    /** `pattern` without what only PCRE has, which changes the time it takes and not its answer. */
    private static function plain(string $pattern): string
    {
        return str_replace(')*+', ')*', $pattern);
    }
}
