<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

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
use Lunarlight\Tools\RustConstants;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** Every pattern and every list of words is the Rust crate's, so the two cannot drift. */
final class RustSourceTest extends TestCase
{
    /** @return iterable<string, array{string, list<string|int>|string|int}> */
    public static function constants(): iterable
    {
        yield 'credentials' => ['keys.rs CREDENTIALS', KeySets::CREDENTIALS];
        yield 'endings' => ['keys.rs CREDENTIAL_ENDINGS', KeySets::CREDENTIAL_ENDINGS];
        yield 'last words' => ['keys.rs CREDENTIAL_LAST_WORDS', KeySets::CREDENTIAL_LAST_WORDS];
        yield 'private content' => ['keys.rs PRIVATE_CONTENT', KeySets::PRIVATE_CONTENT];
        yield 'setting words' => ['keys.rs SETTING_WORDS', KeySets::SETTING_WORDS];
        yield 'setting endings' => ['keys.rs SETTING_ENDINGS', KeySets::SETTING_ENDINGS];
        yield 'results' => ['keys.rs RESULTS', explode('|', Meaning::RESULTS)];
        yield 'units' => ['keys.rs UNITS', explode('|', Meaning::UNITS)];
        yield 'accounts' => ['keys.rs ACCOUNTS', explode('|', Meaning::ACCOUNTS)];
        yield 'look' => ['scan.rs LOOK', Scan::LOOK];
        yield 'nested' => ['fields.rs NESTED', Fields::NESTED];
        yield 'place' => ['fields.rs PLACE', Words::PLACE];
        yield 'next' => ['fields.rs NEXT', Fields::NEXT];
        yield 'below' => ['fields.rs BELOW', Fields::BELOW];
        yield 'about' => ['fields.rs ABOUT', Words::ABOUT];
        yield 'one word' => ['fields.rs ONE_WORD', Fields::ONE_WORD];
        yield 'words' => ['fields.rs WORDS', Fields::WORDS];
        yield 'shortest key' => ['fields.rs SHORTEST_KEY', Fields::SHORTEST_KEY];
        yield 'shortest password' => ['fields.rs SHORTEST_PASSWORD', Words::SHORTEST_PASSWORD];
        yield 'longest name' => ['fields.rs LONGEST_NAME', Words::LONGEST_NAME];
        yield 'source ends' => ['fields.rs SOURCE_ENDS', Fields::SOURCE_ENDS];
        yield 'source' => ['fields.rs SOURCE', Fields::SOURCE];
        yield 'logins' => ['fields/flags.rs LOGINS', Flags::LOGINS];
        yield 'databases' => ['fields/flags.rs DATABASES', Flags::DATABASES];
        yield 'between' => ['fields/flags.rs BETWEEN', Flags::BETWEEN];
        yield 'private key' => ['block.rs NAME', KeyLines::NAME];
        yield 'edge' => ['block.rs PATTERN', KeyLines::PATTERN];
        yield 'within' => ['block.rs WITHIN', self::plain(KeyLines::WITHIN)];
        yield 'header' => ['block.rs HEADER', KeyLines::HEADER];
        yield 'body' => ['block.rs BODY', self::plain(KeyLines::BODY)];
        yield 'full' => ['block.rs FULL', KeyLines::FULL];
        yield 'body start' => ['block.rs BODY_START', self::plain(KeyLines::BODY_START)];
        yield 'run' => ['block.rs RUN', KeyLines::RUN];
        yield 'random' => ['shape.rs RANDOM', Shape::RANDOM];
        yield 'readings' => ['rules.rs READINGS', 8];
        yield 'layers' => ['gate.rs MOST_LAYERS', Gate::MOST_LAYERS];
    }

    /** @param list<string|int>|string|int $expected */
    #[DataProvider('constants')]
    public function testTheConstantIsTheRustOne(string $constant, array|string|int $expected): void
    {
        [$file, $name] = explode(' ', $constant);

        self::assertSame((array) $expected, RustConstants::in("crates/lunarlight-redact/src/{$file}", $name));
    }

    public function testTheShapesAreTheRustOnes(): void
    {
        $shapes = [];
        foreach (Shape::STANDARD as [$name, $pattern, $proof]) {
            $proof = match ($proof) {
                Shape::RANDOM => ['Some', 'RANDOM'],
                null => ['None'],
                default => ['Some', self::plain($proof)],
            };
            $shapes = $name === KeyLines::NAME
                ? [...$shapes, 'block::NAME', 'block::PATTERN', ...$proof]
                : [...$shapes, $name, self::plain($pattern), ...$proof];
        }

        self::assertSame($shapes, RustConstants::in('crates/lunarlight-redact/src/shape.rs', 'SHAPES'));
    }

    public function testTheLongestLineAndTheLongestEdgeAreTheRustOnes(): void
    {
        $edge = RustConstants::in('crates/lunarlight-redact/src/block.rs', 'LONGEST_EDGE');
        self::assertSame(['-----BEGIN PRIVATE KEY', 'len', 2, 17], $edge);
        self::assertSame(\strlen($edge[0]) + 2 * 17, KeyLines::LONGEST_EDGE);

        $line = RustConstants::in('crates/lunarlight-redact/src/stream.rs', 'LONGEST');
        self::assertSame(Redactor::LONGEST_LINE, array_product($line));
    }

    /** `pattern` without what only PCRE has, which changes the time it takes and not its answer. */
    private static function plain(string $pattern): string
    {
        return str_replace(')*+', ')*', $pattern);
    }
}
