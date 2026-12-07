<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;

/**
 * The moment an HTTP date names (RFC 9110, section 5.6.7), as `Date` and `Retry-After` write it:
 * `Sun, 06 Nov 1994 08:49:37 GMT`, read as the Rust crate `lunarlight-http` reads it.
 *
 * That form, IMF-fixdate, is read with what RFC 5322 also allows of it, such as a zone written as
 * `+0000`, an obsolete zone's name, seconds left out and a comment after the zone. The weekday has
 * to be one, but it is not held against the date: it says nothing the date does not, and
 * services copy examples that name the wrong one. The two obsolete forms of HTTP are not read.
 */
final class HttpDate
{
    /** The longest date read: the form a sender writes is 29 bytes, and anything far longer is not a date. */
    private const int MOST = 64;

    /** The names a date may open with, as HTTP spells them. */
    private const array WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

    private const array MONTHS = [
        'jan' => 1, 'feb' => 2, 'mar' => 3, 'apr' => 4, 'may' => 5, 'jun' => 6,
        'jul' => 7, 'aug' => 8, 'sep' => 9, 'oct' => 10, 'nov' => 11, 'dec' => 12,
    ];

    /** The obsolete zones RFC 5322 names, by their offset in hours. */
    private const array ZONES = [
        'ut' => 0, 'gmt' => 0, 'z' => 0, 'est' => -5, 'edt' => -4, 'cst' => -6, 'cdt' => -5,
        'mst' => -7, 'mdt' => -6, 'pst' => -8, 'pdt' => -7,
    ];

    /** The last second a moment may be, as the Rust crate's timestamps hold one: 9999-12-30T22:00:00Z. */
    private const int LAST = 253_402_207_200;

    /** What RFC 5322 reads as space between the parts of a date: ASCII's space characters. */
    private const string SPACE = " \t\n\f\r";

    /** The seconds since 1970 that `text` names, or null where it is no date. */
    public static function seconds(#[SensitiveParameter] string $text): ?int
    {
        $text = trim($text, " \t");
        if (\strlen($text) > self::MOST) {
            return null;
        }
        $comma = strpos($text, ',');
        if ($comma !== false) {
            $date = substr($text, $comma + 1);
            if (!\in_array(substr($text, 0, $comma), self::WEEKDAYS, true) || str_contains($date, ',')) {
                return null;
            }
            $text = ltrim($date, " \t");
        }

        return self::read($text);
    }

    private static function read(#[SensitiveParameter] string $text): ?int
    {
        $pattern = '/^[' . self::SPACE . ']*(?<day>[0-9]{1,2})[' . self::SPACE . ']+'
            . '(?<month>[A-Za-z]{3})[' . self::SPACE . ']+'
            . '(?<year>[0-9]{2,4})[' . self::SPACE . ']+'
            . '(?<hour>[0-9]{2})[' . self::SPACE . ']*:[' . self::SPACE . ']*(?<minute>[0-9]{2})'
            . '(?:[' . self::SPACE . ']*:[' . self::SPACE . ']*(?<second>[0-9]{2})[' . self::SPACE . ']+|[' . self::SPACE . ']+)'
            . '(?<zone>[+-][0-9]{4}|[^' . self::SPACE . ']{1,5})'
            . '(?<rest>.*)$/sD';
        if (preg_match($pattern, $text, $found) !== 1 || !self::commentAlone($found['rest'])) {
            return null;
        }
        $month = self::MONTHS[strtolower($found['month'])] ?? null;
        $offset = self::offset($found['zone']);
        [$day, $hour, $minute] = [(int) $found['day'], (int) $found['hour'], (int) $found['minute']];
        $second = min((int) $found['second'], 59);
        $year = self::year($found['year']);
        if ($month === null || $offset === null || $day < 1 || $day > self::longest($year, $month)
            || $hour > 23 || $minute > 59 || (int) $found['second'] > 60) {
            return null;
        }
        $at = self::days($year, $month, $day) * 86_400 + $hour * 3600 + $minute * 60 + $second - $offset;

        return $at <= self::LAST ? $at : null;
    }

    /**
     * The year `digits` names: an obsolete one of two digits from 1950 to 2049, and one of three
     * from 1900, as RFC 5322 reads them.
     */
    private static function year(#[SensitiveParameter] string $digits): int
    {
        $year = (int) $digits;

        return match (\strlen($digits)) {
            2 => $year <= 49 ? $year + 2000 : $year + 1900,
            3 => $year + 1900,
            default => $year,
        };
    }

    /** The offset `zone` names, in seconds, or null where it names none. */
    private static function offset(#[SensitiveParameter] string $zone): ?int
    {
        if (preg_match('/^([+-])([0-9]{2})([0-9]{2})$/D', $zone, $parts) === 1) {
            [$hours, $minutes] = [(int) $parts[2], (int) $parts[3]];
            if ($hours > 25 || $minutes > 59) {
                return null;
            }

            return ($parts[1] === '-' ? -1 : 1) * ($hours * 3600 + $minutes * 60);
        }
        $name = strtolower($zone);
        if (isset(self::ZONES[$name])) {
            return self::ZONES[$name] * 3600;
        }

        // A military zone of one letter, and a name of three letters or more that is not known,
        // are each read as `-0000`, as RFC 5322 asks in section 4.3.
        return preg_match('/^(?:[a-ik-z]|[a-z]{3,})$/D', $name) === 1 ? 0 : null;
    }

    /** Whether `rest`, what follows the zone, is space and at most one comment. */
    private static function commentAlone(#[SensitiveParameter] string $rest): bool
    {
        $rest = ltrim($rest, self::SPACE);
        if ($rest === '') {
            return true;
        }
        if ($rest[0] !== '(') {
            return false;
        }
        $depth = 1;
        $escaped = false;
        $at = 1;
        for (; $at < \strlen($rest) && $depth > 0; ++$at) {
            $byte = $rest[$at];
            if ($escaped) {
                $escaped = false;
            } elseif ($byte === '\\') {
                $escaped = true;
            } elseif ($byte === ')') {
                --$depth;
            } elseif ($byte === '(') {
                ++$depth;
            }
        }

        return $depth === 0 && ltrim(substr($rest, $at), self::SPACE) === '';
    }

    /** How many days the month `month` of `year` has. The year 0 is one, as the proleptic calendar has it. */
    private static function longest(int $year, int $month): int
    {
        $leap = $year % 4 === 0 && ($year % 100 !== 0 || $year % 400 === 0);

        return [31, $leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][$month - 1];
    }

    /** The days from 1970-01-01 to the date, by the proleptic Gregorian calendar. */
    private static function days(int $year, int $month, int $day): int
    {
        $year -= $month <= 2 ? 1 : 0;
        $era = intdiv($year - ($year < 0 ? 399 : 0), 400);
        $ofEra = $year - $era * 400;
        $ofYear = intdiv(153 * ($month + ($month > 2 ? -3 : 9)) + 2, 5) + $day - 1;
        $ofEra = $ofEra * 365 + intdiv($ofEra, 4) - intdiv($ofEra, 100) + $ofYear;

        return $era * 146_097 + $ofEra - 719_468;
    }
}
