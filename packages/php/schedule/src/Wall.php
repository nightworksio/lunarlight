<?php

declare(strict_types=1);

namespace Lunarlight\Schedule;

use DateTimeImmutable;
use DateTimeZone;
use ValueError;

/**
 * A time on a wall clock, to the second, with no zone: a date and a time of day, as the Rust
 * crate's `jiff::civil::DateTime` holds one, in the years `jiff` holds.
 *
 * It is a time the calendar has, so a day past its month's end or an hour past 23 is a mistake
 * in the code that makes one, and is refused as one.
 */
final readonly class Wall
{
    /** The seconds in a day. */
    private const int DAY = 86_400;

    /** The first and the last year a wall clock is read in, as the Rust crate's `jiff` holds them. */
    public const int FIRST_YEAR = -9999;

    public const int LAST_YEAR = 9999;

    /** @throws ValueError where it is no time the calendar has, or is outside the years read */
    public function __construct(
        public int $year,
        public int $month,
        public int $day,
        public int $hour = 0,
        public int $minute = 0,
        public int $second = 0,
    ) {
        if (
            $year < self::FIRST_YEAR || $year > self::LAST_YEAR
            || $month < 1 || $month > 12
            || $day < 1 || $day > Calendar::daysIn($year, $month)
            || $hour < 0 || $hour > 23 || $minute < 0 || $minute > 59 || $second < 0 || $second > 59
        ) {
            $written = \sprintf('%d-%d-%d %d:%d:%d', $year, $month, $day, $hour, $minute, $second);

            throw new ValueError("{$written} is no time on a wall clock");
        }
    }

    /** The second `at` falls in on `zone`'s wall clock, or nothing outside the years it is read in. */
    public static function of(DateTimeZone $zone, DateTimeImmutable $at): ?self
    {
        $local = $at->setTimezone($zone);

        return self::fromSeconds($local->getTimestamp() + $local->getOffset());
    }

    /** The wall clock as seconds from 1970, as if it were UTC's. */
    public function seconds(): int
    {
        return Calendar::days($this->year, $this->month, $this->day) * self::DAY
            + $this->hour * 3600
            + $this->minute * 60
            + $this->second;
    }

    /** The minute after its minute, on the minute, or nothing past the last year. */
    public function nextMinute(): ?self
    {
        return self::fromSeconds($this->seconds() - $this->second + 60);
    }

    /** The wall clock `seconds` from 1970, as if it were UTC's, or nothing outside the years it is read in. */
    public static function fromSeconds(int $seconds): ?self
    {
        $days = intdiv($seconds - (($seconds % self::DAY) + self::DAY) % self::DAY, self::DAY);
        $rest = $seconds - $days * self::DAY;
        [$year, $month, $day] = Calendar::civil($days);
        if ($year < self::FIRST_YEAR || $year > self::LAST_YEAR) {
            return null;
        }

        return new self($year, $month, $day, intdiv($rest, 3600), intdiv($rest % 3600, 60), $rest % 60);
    }

    /** The same day at `minute` minutes past midnight, on the minute. */
    public function at(int $minute): self
    {
        return new self($this->year, $this->month, $this->day, intdiv($minute, 60), $minute % 60);
    }

    /** The same time of day `days` on from it, or nothing outside the years it is read in. */
    public function plusDays(int $days): ?self
    {
        return self::fromSeconds($this->seconds() + $days * self::DAY);
    }
}
