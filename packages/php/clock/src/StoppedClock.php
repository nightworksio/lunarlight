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
        // `@-1.25` is a quarter of a second before `@-1`, so the fraction is added on its own,
        // with its sign: before 1970 it takes the time back from the whole second.
        $seconds = intdiv($this->at, self::MICROSECONDS);

        return new DateTimeImmutable("@{$seconds}")->modify(sprintf('%+d usec', $this->at % self::MICROSECONDS));
    }

    /** It tells `at` from now on, forwards or back, as a host does that sets its own clock. */
    public function set(DateTimeInterface $at): void
    {
        $this->at = $at->getTimestamp() * self::MICROSECONDS + $at->getMicrosecond();
    }

    /** It tells the time `milliseconds` later, or earlier where that is below zero. */
    public function advance(int $milliseconds): void
    {
        $this->at += $milliseconds * 1000;
    }
}
