<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * Reading a day out of the way a format writes it, as `YYYY-MM-DD`. A date that is not a day of
 * the calendar is refused: parsers that roll an impossible component forward book 31 February on
 * 3 March without a word, and a year written in two digits where four were asked for lands in the
 * first century.
 *
 * @internal
 */
final class Day
{
    /** The first year a file is believed to mean. */
    private const int EARLIEST_YEAR = 1000;

    private const int LATEST_YEAR = 9999;

    private const int HALF_A_CENTURY = 50;

    private const int HALF_A_YEAR = 6;

    /** The day of `year`, `month` and `date`, where the calendar has it. */
    public static function of(int $year, int $month, int $date): string|Flaw
    {
        $leap = $year % 4 === 0 && ($year % 100 !== 0 || $year % 400 === 0);
        $long = [31, $leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][$month - 1] ?? null;
        if ($year < self::EARLIEST_YEAR || $year > self::LATEST_YEAR || $long === null || $date < 1 || $date > $long) {
            return Flaw::Date;
        }

        return \sprintf('%04d-%02d-%02d', $year, $month, $date);
    }

    /**
     * The year and the month of `day`.
     *
     * @return array{int, int}
     */
    public static function parts(#[SensitiveParameter] string $day): array
    {
        return [(int) substr($day, 0, 4), (int) substr($day, 5, 2)];
    }

    /** The number `text` writes in ASCII digits alone, or nothing. */
    public static function number(#[SensitiveParameter] string $text): ?int
    {
        return $text !== '' && Text::digits($text) ? (int) $text : null;
    }

    /** The four-digit year of `twoDigits`, the one within fifty years of `around`. */
    public static function century(int $twoDigits, int $around): int
    {
        $candidate = intdiv($around, 100) * 100 + $twoDigits;
        if ($candidate - $around > self::HALF_A_CENTURY) {
            return $candidate - 100;
        }

        return $around - $candidate > self::HALF_A_CENTURY ? $candidate + 100 : $candidate;
    }

    /**
     * How the year of an entry date written without one differs from its value date's: one back
     * where the entry is booked in a month more than half a year after the value date's, and one
     * on where more than half a year before it.
     */
    public static function entryYearOffset(int $entryMonth, int $valueMonth): int
    {
        $gap = $entryMonth - $valueMonth;

        return $gap > self::HALF_A_YEAR ? -1 : ($gap < -self::HALF_A_YEAR ? 1 : 0);
    }

    /** Two digits, as a number. */
    public static function two(#[SensitiveParameter] string $text): int|Flaw
    {
        return (\strlen($text) === 2 ? self::number($text) : null) ?? Flaw::Date;
    }

    /** The `YYMMDD` of SWIFT, its century the one around `around`. */
    public static function swift(#[SensitiveParameter] string $text, int $around): string|Flaw
    {
        $year = self::number(substr($text, 0, 2));
        [$month, $date] = [self::two(substr($text, 2, 2)), self::two(substr($text, 4))];
        if (\strlen($text) < 4 || $year === null || $month instanceof Flaw || $date instanceof Flaw) {
            return Flaw::Date;
        }

        return self::of(self::century($year, $around), $month, $date);
    }

    /** The `DDMMYY` of CODA, its century the one around `around`. */
    public static function coda(#[SensitiveParameter] string $text, int $around): string|Flaw
    {
        [$date, $month, $year] = [
            self::two(substr($text, 0, 2)),
            self::two(substr($text, 2, 2)),
            self::two(substr($text, 4)),
        ];
        if (\strlen($text) < 4 || $date instanceof Flaw || $month instanceof Flaw || $year instanceof Flaw) {
            return Flaw::Date;
        }

        return self::of(self::century($year, $around), $month, $date);
    }

    /** An ISO 8601 day, `YYYY-MM-DD`, or the day of a time written after it with a `T`. */
    public static function iso(#[SensitiveParameter] string $text): string|Flaw
    {
        $trimmed = Text::trim($text);
        [$date, $time] = \strlen($trimmed) >= 10 ? [substr($trimmed, 0, 10), substr($trimmed, 10)] : [$trimmed, ''];
        if ($time !== '' && !str_starts_with($time, 'T')) {
            return Flaw::Date;
        }

        return self::patterned('YYYY-MM-DD', $date);
    }

    /**
     * The day `text` writes as `pattern` says: `Y`, `M` and `D` are the digits of the year, the
     * month and the day, `#` a digit that is passed over, and any other character itself.
     */
    public static function patterned(string $pattern, #[SensitiveParameter] string $text): string|Flaw
    {
        if (\strlen($text) !== \strlen($pattern)) {
            return Flaw::Date;
        }
        $read = ['Y' => 0, 'M' => 0, 'D' => 0];
        foreach (str_split($pattern) as $at => $wanted) {
            $glyph = $text[$at];
            $digit = strspn($glyph, '0123456789') === 1;
            if ($wanted === 'Y' || $wanted === 'M' || $wanted === 'D') {
                if (!$digit) {
                    return Flaw::Date;
                }
                $read[$wanted] = $read[$wanted] * 10 + (int) $glyph;
            } elseif ($wanted === '#' ? !$digit : $glyph !== $wanted) {
                return Flaw::Date;
            }
        }

        return self::of($read['Y'], $read['M'], $read['D']);
    }

    /** The `M/D/YYYY` of an American export, or an ISO day. */
    public static function slashed(#[SensitiveParameter] string $text): string|Flaw
    {
        $trimmed = Text::trim($text);
        $parts = explode('/', $trimmed);
        if (\count($parts) !== 3) {
            return self::iso($trimmed);
        }
        [$month, $date, $year] = $parts;
        if (\strlen($month) > 2 || \strlen($date) > 2 || \strlen($year) !== 4) {
            return Flaw::Date;
        }
        [$y, $m, $d] = [self::number($year), self::number($month), self::number($date)];

        return $y === null || $m === null || $d === null ? Flaw::Date : self::of($y, $m, $d);
    }
}
