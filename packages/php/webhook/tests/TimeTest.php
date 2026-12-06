<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use DateTimeImmutable;
use Lunarlight\Webhook\Internal\Time;
use PHPUnit\Framework\TestCase;

final class TimeTest extends TestCase
{
    /** As the Rust crate reads a moment: towards 1970 from either side, where PHP rounds down. */
    public function testThePartOfASecondIsDropped(): void
    {
        foreach ([
            '1970-01-01T00:00:00.000000Z' => 0,
            '1970-01-01T00:00:00.999999Z' => 0,
            '1970-01-01T00:00:01.500000Z' => 1,
            '1969-12-31T23:59:59.500000Z' => 0,
            '1969-12-31T23:59:59.000001Z' => 0,
            '1969-12-31T23:59:59.000000Z' => -1,
            '1969-12-31T23:59:58.999999Z' => -1,
            '1969-12-31T23:59:58.000000Z' => -2,
            '2026-01-01T00:00:00.250000Z' => 1_767_225_600,
        ] as $moment => $seconds) {
            self::assertSame($seconds, Time::seconds(new DateTimeImmutable($moment)), $moment);
        }
    }

    public function testWithoutAMomentItIsThisOne(): void
    {
        $before = time();
        $now = Time::seconds(null);
        self::assertGreaterThanOrEqual($before, $now);
        self::assertLessThanOrEqual(time(), $now);
    }
}
