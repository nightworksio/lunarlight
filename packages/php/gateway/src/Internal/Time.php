<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Internal;

use DateTimeImmutable;
use DateTimeInterface;
use Lunarlight\Backoff\Backoff;
use ValueError;

/**
 * The instants a session is told and names, in microseconds since 1970, and the waits between
 * them, in microseconds too.
 *
 * @internal
 */
final class Time
{
    /** The last instant Rust's timestamps hold, late in the year 9999, where every later one ends. */
    public const int LAST = 253_402_207_200_999_999;

    /**
     * The most seconds from 1970 either way a time told may be: as far as a JavaScript `Date`
     * reaches, about 273,790 years, so every microsecond of it and a wait after it fit an int.
     */
    private const int FARTHEST = 8_640_000_000_000;

    /**
     * `now` in microseconds since 1970.
     *
     * @throws ValueError where it is farther from 1970 than a session holds
     */
    public static function micros(DateTimeInterface $now): int
    {
        $seconds = $now->getTimestamp();
        if ($seconds < -self::FARTHEST || $seconds > self::FARTHEST) {
            throw new ValueError('the time is farther from 1970 than a session holds');
        }

        return $seconds * 1_000_000 + $now->getMicrosecond();
    }

    /** The instant `wait` microseconds after `now`, or the last there is where that is past it. */
    public static function later(int $now, int $wait): int
    {
        // A sum too large for an int is a float in PHP, and past the last instant all the same.
        return min($now + $wait, self::LAST);
    }

    /** The instant `at` names, where it names one. */
    public static function instant(?int $at): ?DateTimeImmutable
    {
        if ($at === null) {
            return null;
        }
        $seconds = intdiv($at, 1_000_000);
        $micros = $at % 1_000_000;
        if ($micros < 0) {
            --$seconds;
            $micros += 1_000_000;
        }

        return DateTimeImmutable::createFromTimestamp($seconds)->setMicrosecond($micros);
    }

    /**
     * `milliseconds`, a wait a caller chose, in microseconds.
     *
     * @throws ValueError naming `what` where it is below 0 or longer than {@see Backoff::MOST}
     */
    public static function chosen(int $milliseconds, string $what): int
    {
        if ($milliseconds < 0 || $milliseconds > Backoff::MOST) {
            throw new ValueError("{$what} is a count of milliseconds to " . Backoff::MOST . ", not {$milliseconds}");
        }

        return $milliseconds * 1000;
    }

    /** `seconds`, a wait a platform named, in microseconds, held to the last instant there is. */
    public static function named(float $seconds): int
    {
        $micros = $seconds * 1_000_000;

        return $micros < self::LAST ? (int) $micros : self::LAST;
    }
}
