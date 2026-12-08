<?php

declare(strict_types=1);

namespace Lunarlight\Http\Internal;

/**
 * The proleptic Gregorian calendar, as the dates a response names are counted in.
 *
 * @internal
 */
final class Calendar
{
    /** The last second a moment may be, as the Rust crate's timestamps hold one: 9999-12-30T22:00:00Z. */
    public const int LAST = 253_402_207_200;

    /** How many days the month `month` of `year` has. The year 0 is one, as the proleptic calendar has it. */
    public static function longest(int $year, int $month): int
    {
        $leap = $year % 4 === 0 && ($year % 100 !== 0 || $year % 400 === 0);

        return [31, $leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][$month - 1];
    }

    /** The days from 1970-01-01 to the date. */
    public static function days(int $year, int $month, int $day): int
    {
        $year -= $month <= 2 ? 1 : 0;
        // The era is the year divided by 400 and rounded down, before the year 0 as after it.
        $era = (int) floor($year / 400);
        $ofEra = $year - $era * 400;
        $ofYear = intdiv(153 * ($month + ($month > 2 ? -3 : 9)) + 2, 5) + $day - 1;
        $ofEra = $ofEra * 365 + intdiv($ofEra, 4) - intdiv($ofEra, 100) + $ofYear;

        return $era * 146_097 + $ofEra - 719_468;
    }
}
