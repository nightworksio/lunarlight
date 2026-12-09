<?php

declare(strict_types=1);

namespace Lunarlight\Schedule\Internal;

use DateTimeImmutable;
use DateTimeZone;

/**
 * A minute on a wall clock, with no zone: a date and a time of day, as the Rust crate's
 * `jiff::civil::DateTime` holds one to the minute.
 *
 * @internal
 */
final readonly class Wall
{
    /** The seconds in a day. */
    private const int DAY = 86_400;

    /** The first and the last year a wall clock is read in, as the Rust crate's `jiff` holds them. */
    public const int FIRST_YEAR = -9999;

    public const int LAST_YEAR = 9999;

    public function __construct(
        public int $year,
        public int $month,
        public int $day,
        public int $hour = 0,
        public int $minute = 0,
    ) {}

    /** The minute `at` falls in on `zone`'s wall clock. */
    public static function of(DateTimeZone $zone, DateTimeImmutable $at): self
    {
        $local = $at->setTimezone($zone);

        return new self(
            (int) $local->format('Y'),
            (int) $local->format('n'),
            (int) $local->format('j'),
            (int) $local->format('G'),
            (int) $local->format('i'),
        );
    }

    /** The wall clock as seconds from 1970, as if it were UTC's. */
    public function seconds(): int
    {
        return Calendar::days($this->year, $this->month, $this->day) * self::DAY
            + $this->hour * 3600
            + $this->minute * 60;
    }

    /** The minute after it, or nothing past the last year. */
    public function nextMinute(): ?self
    {
        return self::fromSeconds($this->seconds() + 60);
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

        return new self($year, $month, $day, intdiv($rest, 3600), intdiv($rest % 3600, 60));
    }

    /** The same day at `minute` minutes past midnight. */
    public function at(int $minute): self
    {
        return new self($this->year, $this->month, $this->day, intdiv($minute, 60), $minute % 60);
    }

    /** The day `days` on from it, or nothing outside the years it is read in. */
    public function plusDays(int $days): ?self
    {
        $wall = self::fromSeconds(new self($this->year, $this->month, $this->day)->seconds() + $days * self::DAY);

        return $wall?->at($this->hour * 60 + $this->minute);
    }
}
