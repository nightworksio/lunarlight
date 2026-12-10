<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Lunarlight\Bytes\Lines;
use PHPUnit\Framework\TestCase;

final class LinesTest extends TestCase
{
    public function testALineEndsAtEachOfTheThreeEnds(): void
    {
        $text = "a\nb\r\nc\rd\n\n\r\r\ne";
        $lines = Lines::of($text);
        $expected = [1, 1, 2, 2, 2, 3, 3, 4, 4, 5, 6, 7, 7, 8, 8];
        $found = [];
        $counted = [];
        foreach (array_keys($expected) as $at) {
            $found[] = $lines->line($at);
            $counted[] = Lines::lineOf($text, $at);
        }
        self::assertSame($expected, $found);
        self::assertSame($expected, $counted);
    }

    public function testATextWithoutAnEndIsOneLine(): void
    {
        self::assertSame([1, 1, 1], [Lines::of('')->line(0), Lines::of('abc')->line(2), Lines::of('abc')->line(9)]);
        self::assertSame([2, 2], [Lines::of("\r")->line(1), Lines::of("a\r\n")->line(3)]);
        self::assertSame(1, Lines::of("a\r\n")->line(2));
    }

    public function testManyLinesAreFoundByHalving(): void
    {
        $text = str_repeat("x\n", 100_000);
        $lines = Lines::of($text);
        foreach ([0, 1, 2, 199_998, 199_999, 200_000] as $at) {
            self::assertSame(Lines::lineOf($text, $at), $lines->line($at), (string) $at);
        }
    }
}
