<?php

declare(strict_types=1);

namespace Lunarlight\Clock\Tests;

use DateTimeImmutable;
use DateTimeZone;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Clock\SystemClock;
use PHPUnit\Framework\TestCase;

final class ClockTest extends TestCase
{
    public function testTheMachineTellsTheTimeInUtc(): void
    {
        $before = microtime(true);
        $now = new SystemClock()->now();
        self::assertSame('UTC', $now->getTimezone()->getName());
        self::assertGreaterThanOrEqual((int) $before, $now->getTimestamp());
        self::assertLessThanOrEqual(microtime(true), (float) $now->format('U.u'));
    }

    public function testAStoppedClockTellsTheTimeItWasSetToAndStandsStill(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('2027-01-15T09:00:00.75+01:00'));
        self::assertSame('2027-01-15T08:00:00.750000+00:00', $clock->now()->format('Y-m-d\TH:i:s.uP'));
        self::assertEquals($clock->now(), $clock->now());
        $clock->set(new DateTimeImmutable('2000-02-29T12:00:00Z'));
        self::assertSame('2000-02-29T12:00:00.000000+00:00', $clock->now()->format('Y-m-d\TH:i:s.uP'));
    }

    public function testItIsMovedForwardsAndBackByMilliseconds(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00.999Z'));
        $clock->advance(2);
        self::assertSame('2027-01-15T08:00:01.001000', $clock->now()->format('Y-m-d\TH:i:s.u'));
        $clock->advance(-1002);
        self::assertSame('2027-01-15T07:59:59.999000', $clock->now()->format('Y-m-d\TH:i:s.u'));
    }

    public function testATimeBefore1970KeepsItsFraction(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('1969-12-31T23:59:59.25', new DateTimeZone('UTC')));
        self::assertSame('1969-12-31T23:59:59.250000', $clock->now()->format('Y-m-d\TH:i:s.u'));
        $clock->advance(-250);
        self::assertSame('1969-12-31T23:59:59.000000', $clock->now()->format('Y-m-d\TH:i:s.u'));
        $clock->advance(-1250);
        self::assertSame('1969-12-31T23:59:57.750000', $clock->now()->format('Y-m-d\TH:i:s.u'));
        $clock->set(new DateTimeImmutable('+100000-01-01T00:00:00Z'));
        self::assertSame('100000-01-01', $clock->now()->format('Y-m-d'));
    }
}
