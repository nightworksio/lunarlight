<?php

declare(strict_types=1);

namespace Lunarlight\Clock;

use DateTimeImmutable;
use DateTimeInterface;

/**
 * A clock that stands still until it is set or moved: for a test, which has to know the time
 * its code reads.
 *
 * It tells the time to the microsecond, in UTC, as PHP's times hold it.
 */
final class StoppedClock implements Clock
{
    private const int MICROSECONDS = 1_000_000;

    /** The time it tells, in microseconds since 1970. */
    private int $at;

    /** A clock at `at`. */
    public function __construct(DateTimeInterface $at)
    {
        $this->set($at);
    }

    public function now(): DateTimeImmutable
    {
        // Whole seconds below the time, so that the fraction is never below zero before 1970.
        $micro = $this->at % self::MICROSECONDS;
        $micro += $micro < 0 ? self::MICROSECONDS : 0;
        $seconds = intdiv($this->at - $micro, self::MICROSECONDS);

        // `@-1.25` is a quarter of a second before `@-1`, so the fraction is added on its own.
        return new DateTimeImmutable("@{$seconds}")->modify("+{$micro} usec");
    }

    /** It tells `at` from now on, forwards or back, as a host does that sets its own clock. */
    public function set(DateTimeInterface $at): void
    {
        $this->at = (int) $at->format('U') * self::MICROSECONDS + (int) $at->format('u');
    }

    /** It tells the time `milliseconds` later, or earlier where that is below zero. */
    public function advance(int $milliseconds): void
    {
        $this->at += $milliseconds * 1000;
    }
}
