<?php

declare(strict_types=1);

namespace Lunarlight\Shown\Tests;

use Lunarlight\Shown\Shown;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** The lists of characters are the Rust crate's tables, so that the two cannot drift. */
final class TablesTest extends TestCase
{
    public function testTheFormatCharactersAreTheRustCrates(): void
    {
        // Each range of the Rust crate is written as the code points of its ends.
        self::assertSame(Tables::of('shown')['FORMAT'] ?? null, self::php(Shown::FORMAT));
        self::assertCount(19, self::php(Shown::FORMAT));
    }

    public function testTheLineSeparatorsAreTheRustCrates(): void
    {
        self::assertSame(Tables::of('shown')['LINE_SEPARATORS'] ?? null, [0x2028, 0x2029]);
        self::assertSame(self::php(Shown::LINE_SEPARATORS), [[0x2028, 0x2028], [0x2029, 0x2029]]);
    }

    /**
     * The ranges of a PCRE character class body of `\x{…}` and `\x{…}-\x{…}`.
     *
     * @return list<array{int, int}>
     */
    private static function php(string $class): array
    {
        preg_match_all(
            '/\\\\x\{([0-9a-f]+)\}(?:-\\\\x\{([0-9a-f]+)\})?/',
            $class,
            $ranges,
            PREG_SET_ORDER | PREG_UNMATCHED_AS_NULL,
        );
        self::assertSame(
            $class,
            implode('', array_map(static fn(array $range): string => (string) $range[0], $ranges)),
            'the class is ranges and nothing else',
        );

        return array_map(
            static fn(array $range): array => [
                (int) hexdec((string) $range[1]),
                (int) hexdec($range[2] ?? (string) $range[1]),
            ],
            $ranges,
        );
    }
}
