<?php

declare(strict_types=1);

namespace Lunarlight\Shown\Tests;

use Lunarlight\Shown\Shown;
use Lunarlight\Tools\Files;
use PHPUnit\Framework\TestCase;

/** The lists of characters are the Rust crate's, so that the two cannot drift. */
final class RustSourceTest extends TestCase
{
    private const string SOURCE = 'crates/lunarlight-shown/src/lib.rs';

    public function testTheFormatCharactersAreTheRustCrates(): void
    {
        self::assertSame(self::rust('FORMAT'), self::php(Shown::FORMAT));
        self::assertCount(19, self::php(Shown::FORMAT));
    }

    public function testTheLineSeparatorsAreTheRustCrates(): void
    {
        self::assertSame(self::rust('LINE_SEPARATORS'), [[0x2028, 0x2029]]);
        self::assertSame(self::php(Shown::LINE_SEPARATORS), [[0x2028, 0x2028], [0x2029, 0x2029]]);
    }

    /**
     * The ranges of the constant `name` of the Rust crate, each `'\u{…}'..='\u{…}'`.
     *
     * @return list<array{int, int}>
     */
    private static function rust(string $name): array
    {
        $source = Files::read(Files::repository(self::SOURCE));
        self::assertSame(1, preg_match("/^const {$name}: [^=]+= (.*?);$/ms", $source, $declared));
        preg_match_all(
            "/'\\\\u\\{([0-9a-f]+)\\}'\\.\\.='\\\\u\\{([0-9a-f]+)\\}'/",
            $declared[1],
            $ranges,
            PREG_SET_ORDER,
        );

        return array_map(static fn(array $range): array => [(int) hexdec($range[1]), (int) hexdec($range[2])], $ranges);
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
