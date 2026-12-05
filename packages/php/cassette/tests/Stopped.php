<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use DateTimeImmutable;
use Lunarlight\Cassette\Clock;

/** A clock that stands still until a test moves it. */
final class Stopped implements Clock
{
    /** The time it tells, in microseconds since 1970. */
    private int $at;

    public function __construct(string $at = '2027-01-15T08:00:00.75Z')
    {
        $this->at = (int) new DateTimeImmutable($at)->format('Uu');
    }

    public function now(): DateTimeImmutable
    {
        $seconds = intdiv($this->at, 1_000_000);
        $micro = $this->at - $seconds * 1_000_000;

        return new DateTimeImmutable(\sprintf('@%d.%06d', $seconds, $micro));
    }

    /** Moves the clock on by `milliseconds`, or back where that is less than nothing. */
    public function move(int $milliseconds): void
    {
        $this->at += $milliseconds * 1000;
    }
}
