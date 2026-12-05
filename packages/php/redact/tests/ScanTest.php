<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Internal\Scan;
use Lunarlight\Redact\Internal\Span;
use PHPUnit\Framework\TestCase;

/** How far a value, a list and a run of spans reach, which a text alone seldom tells. */
final class ScanTest extends TestCase
{
    public function testAQuoteClosesAtItsOwnLevelOrTheOneAroundIt(): void
    {
        foreach ([
            [0, 0, true], [1, 0, false], [2, 0, true], [3, 0, false], [0, 1, true], [1, 1, true], [2, 1, false],
            [3, 1, false], [5, 1, true], [1, 3, true], [3, 3, true], [4, 3, false], [7, 3, false], [11, 3, true],
        ] as [$escapes, $level, $closes]) {
            self::assertSame($closes, Scan::closes($escapes, $level), "{$escapes} at {$level}");
        }
    }

    public function testAValueEndsWhereItsQuoteOrTheStringAroundItDoes(): void
    {
        foreach ([
            ['"a\"b" c', 'a\"b'],
            ['\"a\\\\\"b\" c', 'a\\\\\"b'],
            // Three backslashes for the value, one for the string it is written in.
            ['\\\\\"ab\"x', 'ab'],
            ['"ab', 'ab'],
            ["'a\"b' c", 'a"b'],
            ['x "ab" c', null],
            ['""', null],
            ['ab', null],
        ] as [$text, $value]) {
            $found = Scan::quoted($text, 0);
            self::assertSame($value, $found === null ? null : substr($text, $found[0], $found[1] - $found[0]), $text);
        }
        self::assertSame([5, 7], Scan::quoted('x = "ab" c', 4));
    }

    public function testABracketCountsOutsideAStringOnly(): void
    {
        foreach ([
            ['{"a":"it\'s]"}x', 13],
            ['{"a":"{"},"x":1', 9],
            ['[{"a":[1]},2]x', 13],
            // The string the object is written in ends before the object does.
            ['{\\\\\"a\\\\\":1\",x}', 12],
            ['{a', 2],
            ['{]]}x', 2],
            ['{"a":\'b]\'}x', 10],
        ] as [$text, $end]) {
            self::assertSame($end, Scan::balanced($text, 0), $text);
            self::assertSame($end + 2, Scan::balanced("..{$text}", 2), $text);
        }
    }

    public function testASpanIsFoundAmongManyAsItIsAmongOne(): void
    {
        $spans = array_map(static fn(int $start): Span => new Span($start, $start + 2, 0), [0, 4, 8, 12, 16, 20, 24]);
        for ($at = 0; $at < 28; ++$at) {
            self::assertSame($at % 4 < 2, Span::overlap($spans, $at, $at + 1), "at {$at}");
            self::assertSame($at % 4 !== 2 && $at !== 27, Span::overlap($spans, $at, $at + 2), "from {$at}");
        }
        self::assertFalse(Span::overlap([], 0, 9));
    }
}
