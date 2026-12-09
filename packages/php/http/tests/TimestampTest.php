<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Timestamp;
use PHPUnit\Framework\TestCase;

final class TimestampTest extends TestCase
{
    public function testATimestampIsReadToTheNanosecondAsTheRustCrateReadsOne(): void
    {
        foreach ([
            '1970-01-01T00:00:00Z' => [0, 0],
            '1969-12-31T23:59:59.25Z' => [-1, 250_000_000],
            '2026-01-01T00:00:00,123456789+01' => [1_767_222_000, 123_456_789],
            '2026-01-01T00:00:60Z' => [1_767_225_659, 0],
            '-009999-01-02T01:59:59Z' => [Timestamp::EARLIEST, 0],
            '-009999-01-01T00:00:00-25:59:59' => [Timestamp::EARLIEST, 0],
            '9999-12-30T22:00:00.999999999Z' => [Timestamp::LATEST, 999_999_999],
            '2026-01-01T00:00:00Z[Europe/Amsterdam][u-ca=iso8601]' => [1_767_225_600, 0],
        ] as $text => $moment) {
            self::assertSame($moment, Timestamp::parse($text), $text);
        }
        foreach ([
            '-009999-01-02T01:59:58Z', '-009999-01-01T00:00:00-25:59:58.4', '9999-12-30T22:00:01Z',
            '-000000-01-01T00:00:00Z', '+010000-01-01T00:00:00Z', '-010000-12-31T23:59:59-25:59:59',
            '2026-01-01T00:00:00', '2026-01-01T00:00:00Z[!u-ca=iso8601]',
        ] as $text) {
            self::assertNull(Timestamp::parse($text), $text);
        }
    }

    /**
     * Annotations are read as RFC 9557 writes them, however many parts a time zone's name has and
     * however many keys follow it: no part, key or value takes a frame of PCRE's stack.
     */
    public function testAnnotationsAreReadHoweverManyThereAre(): void
    {
        $moment = '2026-01-01T00:00:00Z';
        foreach (['[!Europe/Amsterdam]', '[a=b-c-d][_x-1=Y]', '[a' . str_repeat('/a', 20_000) . ']'
            . str_repeat('[u-ca=x-y]', 20_000), '[a=b' . str_repeat('-c', 20_000) . ']'] as $annotations) {
            self::assertSame([1_767_225_600, 0], Timestamp::parse($moment . $annotations), $annotations);
        }
        foreach (['[Europe/]', '[Europe//Amsterdam]', '[Europe/Amsterdam', '[a=b-]', '[a=]', '[=b]', '[A=b]',
            '[Etc/GMT+1][a=b', '[a/b][c=d]x', '[a][!b=c]'] as $annotations) {
            self::assertNull(Timestamp::parse($moment . $annotations), $annotations);
        }
    }
}
