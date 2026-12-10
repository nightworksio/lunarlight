<?php

declare(strict_types=1);

namespace Lunarlight\Schedule;

/**
 * The proleptic Gregorian calendar as numbers: the days of a month, a day's weekday, and a date
 * as days from 1970 and back, by Howard Hinnant's algorithms. Each takes any year and works in
 * whole numbers, so a date far from 1970 is counted as exactly as one near it.
 */
final class Calendar
{
    /** The days of a 400-year cycle. */
    private const int CYCLE = 146_097;

    /** Whether `year` has a 29th of February. */
    public static function leap(int $year): bool
    {
        return $year % 4 === 0 && ($year % 100 !== 0 || $year % 400 === 0);
    }

    /** The days of `month` in `year`. */
    public static function daysIn(int $year, int $month): int
    {
        return match ($month) {
            2 => self::leap($year) ? 29 : 28,
            4, 6, 9, 11 => 30,
            default => 31,
        };
    }

    /** The day of the week of a date, Sunday as 0. 1 January 1970 was a Thursday. */
    public static function weekday(int $year, int $month, int $day): int
    {
        return ((self::days($year, $month, $day) + 4) % 7 + 7) % 7;
    }

    /** The days from 1 January 1970 to a date, negative before it. */
    public static function days(int $year, int $month, int $day): int
    {
        $year -= $month <= 2 ? 1 : 0;
        $era = intdiv($year >= 0 ? $year : $year - 399, 400);
        $ofEra = $year - $era * 400;
        $ofYear = intdiv(153 * ($month + ($month > 2 ? -3 : 9)) + 2, 5) + $day - 1;
        $ofCycle = $ofEra * 365 + intdiv($ofEra, 4) - intdiv($ofEra, 100) + $ofYear;

        return $era * self::CYCLE + $ofCycle - 719_468;
    }

    /**
     * The date `days` from 1 January 1970.
     *
     * @return array{int, int, int} the year, the month and the day
     */
    public static function civil(int $days): array
    {
        $days += 719_468;
        $era = intdiv($days >= 0 ? $days : $days - self::CYCLE + 1, self::CYCLE);
        $ofCycle = $days - $era * self::CYCLE;
        $ofEra = intdiv(
            $ofCycle - intdiv($ofCycle, 1460) + intdiv($ofCycle, 36_524) - intdiv($ofCycle, self::CYCLE - 1),
            365,
        );
        $ofYear = $ofCycle - (365 * $ofEra + intdiv($ofEra, 4) - intdiv($ofEra, 100));
        $shifted = intdiv(5 * $ofYear + 2, 153);
        $day = $ofYear - intdiv(153 * $shifted + 2, 5) + 1;
        $month = $shifted + ($shifted < 10 ? 3 : -9);

        return [$ofEra + $era * 400 + ($month <= 2 ? 1 : 0), $month, $day];
    }
}
