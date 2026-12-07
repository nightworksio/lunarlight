<?php

declare(strict_types=1);

namespace Lunarlight\Http\Internal;

use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpDate;
use SensitiveParameter;

/**
 * What a service's rate-limit fields say: how many requests are left, and when there will be
 * more, read as the Rust crate `lunarlight-http` reads them.
 *
 * No standard holds these yet, so each service writes them its own way. The reset is the field
 * that differs most: one writes how long until it comes, another the moment it comes as seconds
 * since 1970, a third that moment as an RFC 3339 timestamp, all under the one name. A count of
 * seconds tells its two meanings apart by its size, as `MOMENT_FROM` says.
 *
 * @internal
 */
final class RateLimit
{
    /**
     * The longest value read. A count, a number of seconds or a timestamp is a few dozen bytes:
     * anything longer is none of them.
     */
    private const int MOST = 64;

    /**
     * The fewest seconds that are read as a moment, the seconds since 1970, rather than as a wait:
     * 10⁹, in September 2001. A wait this long, 31 years, is no wait a service asks for, and a
     * moment before it is one a reset has long passed, so no value is read wrongly either way.
     */
    private const float MOMENT_FROM = 1e9;

    /** The most a wait can be in Rust, 2^64 seconds and less, which the crate refuses past. */
    private const float LONGEST = 18_446_744_073_709_551_616.0;

    /** The largest count, as the Rust crate holds one in 64 bits. */
    private const string MOST_COUNT = '18446744073709551615';

    /** The most an offset may be, in seconds: 25:59:59. */
    private const int MOST_OFFSET = 93_599;

    /**
     * A timestamp as RFC 3339 writes it, with what ISO 8601 also allows of it as the Rust crate
     * reads one: a year of six digits after a sign, the date and the time without their
     * separators, a space or a `t` between them, the time to the hour or the minute alone, a comma
     * before the fraction, and an offset to the hour or the second; and after it, any RFC 9557
     * annotations, which {@see RateLimit::annotated()} reads.
     */
    private const string TIMESTAMP = '/^(?:([+-])([0-9]{6})|([0-9]{4}))(-?)([0-9]{2})\4([0-9]{2})[Tt ]'
        . '([0-9]{2})(?:(:?)([0-9]{2})(?:\8([0-9]{2})(?:[.,]([0-9]{1,9}))?)?)?'
        . '(?:([Zz])|([+-])([0-9]{2})(?:(:?)([0-9]{2})(?:\15([0-9]{2})(?:[.,]([0-9]{1,9}))?)?)?)(\[.*)?$/D';

    /** A part of a time zone's name in an annotation, as RFC 9557 writes one. */
    private const string ZONE_PART = '[_.A-Za-z][_.+\-0-9A-Za-z]*';

    /** An annotation of a key and its values, flagged `!` where it is critical. */
    private const string ANNOTATION = '/^\[(!?)[_a-z][_\-0-9a-z]*=[0-9A-Za-z]+(?:-[0-9A-Za-z]+)*\]/';

    /**
     * How long until the service's rate limit lets another request through, in seconds, as its
     * rate-limit fields say: the first of `RateLimit-Reset`, `X-RateLimit-Reset-After`, which names
     * the seconds to wait, and `X-RateLimit-Reset` that can be read.
     *
     * A reset is the seconds to wait, the moment the limit resets as seconds since 1970, or that
     * moment as an RFC 3339 timestamp or an HTTP date. The moment is measured from the response's
     * `Date`. Null where none is sent or none can be read, and for a moment where the response has
     * no `Date` or the moment is before it.
     *
     * @param list<array{string, string}> $headers
     */
    public static function reset(#[SensitiveParameter] array $headers): ?float
    {
        return self::resetOf($headers, 'ratelimit-reset')
            ?? self::seconds(Headers::first($headers, 'x-ratelimit-reset-after'))
            ?? self::resetOf($headers, 'x-ratelimit-reset');
    }

    /**
     * Whether the service's rate limit says no request is left, as `RateLimit-Remaining` or else
     * `X-RateLimit-Remaining` counts them: the first of the two that is a count.
     *
     * @param list<array{string, string}> $headers
     */
    public static function noneLeft(#[SensitiveParameter] array $headers): bool
    {
        foreach (['ratelimit-remaining', 'x-ratelimit-remaining'] as $name) {
            $count = self::count(Headers::first($headers, $name));
            if ($count !== null) {
                return $count === '0';
            }
        }

        return false;
    }

    /**
     * The reset the header `name` names, as a wait in seconds from when the response was sent.
     *
     * @param list<array{string, string}> $headers
     */
    private static function resetOf(#[SensitiveParameter] array $headers, string $name): ?float
    {
        $text = Headers::first($headers, $name);
        if ($text === null) {
            return null;
        }
        $text = trim($text, " \t");
        if (\strlen($text) > self::MOST) {
            return null;
        }
        $number = self::decimal($text);
        if ($number === null) {
            $date = HttpDate::seconds($text);
            $moment = self::timestamp($text) ?? ($date === null ? null : [$date, 0]);

            return $moment === null ? null : self::until($headers, $moment);
        }
        if ($number < self::MOMENT_FROM) {
            return $number;
        }
        if ($number >= Calendar::LAST + 1) {
            return null;
        }
        // The fraction is the number's own, rounded to nanoseconds once it is multiplied out, as
        // the Rust crate's duration rounds it: the digits as written are not what is read, so
        // `.001` after a billion is the nearest number a 64-bit float holds, a little less. From a
        // billion on, the fraction is at most 1 - 2^-23 and rounds to fewer than a billion
        // nanoseconds.
        $seconds = (int) floor($number);

        return self::until($headers, [$seconds, (int) round(($number - $seconds) * 1e9)]);
    }

    /**
     * How long from the response's `Date` until `moment`, its seconds since 1970 and the
     * nanoseconds after them, in seconds: null where it has no `Date` or the moment is before it.
     *
     * @param list<array{string, string}> $headers
     * @param array{int, int} $moment
     */
    private static function until(#[SensitiveParameter] array $headers, #[SensitiveParameter] array $moment): ?float
    {
        $date = HttpDate::seconds(Headers::first($headers, 'date') ?? '');
        [$seconds, $nanos] = $moment;
        if ($date === null || $seconds < $date) {
            return null;
        }

        return ($seconds - $date) + $nanos / 1e9;
    }

    /** The wait `text` names in seconds, whole or with a fraction: `30`, `1.5`. */
    private static function seconds(#[SensitiveParameter] ?string $text): ?float
    {
        $seconds = $text === null ? null : self::decimal($text);

        return $seconds !== null && $seconds < self::LONGEST ? $seconds : null;
    }

    /**
     * The number `text` writes in decimal digits, with a fraction where it has one, and nothing
     * else: no sign, no exponent, and none of the words a float may be spelled with, such as `inf`.
     */
    private static function decimal(#[SensitiveParameter] string $text): ?float
    {
        $text = trim($text, " \t");
        if (\strlen($text) > self::MOST || preg_match('/^[0-9]+(?:\.[0-9]+)?$/D', $text) !== 1) {
            return null;
        }

        return (float) $text;
    }

    /**
     * The count `text` names, `0` or `4999`, as its digits without the zeros they began with: digits
     * alone, of at most what 64 bits hold.
     */
    private static function count(#[SensitiveParameter] ?string $text): ?string
    {
        $text = trim($text ?? '', " \t");
        if ($text === '' || strspn($text, '0123456789') !== \strlen($text)) {
            return null;
        }
        $digits = ltrim($text, '0');
        $digits = $digits === '' ? '0' : $digits;
        $longest = \strlen(self::MOST_COUNT);

        return \strlen($digits) < $longest || (\strlen($digits) === $longest && strcmp($digits, self::MOST_COUNT) <= 0)
            ? $digits
            : null;
    }

    /**
     * The moment the timestamp `text` names, as its seconds since 1970 and the nanoseconds after
     * them, where it names one with an offset.
     *
     * @return ?array{int, int}
     */
    private static function timestamp(#[SensitiveParameter] string $text): ?array
    {
        if (preg_match(self::TIMESTAMP, $text, $found, PREG_UNMATCHED_AS_NULL) !== 1
            || !self::annotated($found[19] ?? '')) {
            return null;
        }
        $year = $found[1] === null ? (int) $found[3] : (int) $found[2];
        if ($found[1] === '-') {
            if ($year === 0) {
                return null;
            }
            $year = -$year;
        }
        [$month, $day, $hour] = [(int) $found[5], (int) $found[6], (int) $found[7]];
        [$minute, $second] = [(int) ($found[9] ?? 0), (int) ($found[10] ?? 0)];
        if ($month < 1 || $month > 12 || $day < 1
            || $day > Calendar::longest($year, $month) || $hour > 23 || $minute > 59 || $second > 60) {
            return null;
        }
        $offset = self::offset($found);
        if ($offset === null) {
            return null;
        }
        $seconds = Calendar::days($year, $month, $day) * 86_400 + $hour * 3600 + $minute * 60
            + min($second, 59) - $offset;

        // A year past 9999 is past the last moment, and one before -9999 before any `Date`, which
        // names a year of 0 or after: neither is read, as the Rust crate holds no such year.
        return $seconds > Calendar::LAST ? null : [$seconds, self::nanos($found[11])];
    }

    /**
     * The offset a timestamp's parts name, in seconds east, its fraction of a second rounded: null
     * where it is more than 25:59:59.
     *
     * @param array<int, ?string> $found
     */
    private static function offset(#[SensitiveParameter] array $found): ?int
    {
        if ($found[12] !== null) {
            return 0;
        }
        [$hours, $minutes, $seconds] = [(int) $found[14], (int) ($found[16] ?? 0), (int) ($found[17] ?? 0)];
        if ($hours > 25 || $minutes > 59 || $seconds > 59) {
            return null;
        }
        $offset = $hours * 3600 + $minutes * 60 + $seconds + (self::nanos($found[18]) >= 500_000_000 ? 1 : 0);

        return $offset > self::MOST_OFFSET ? null : ($found[13] === '-' ? -$offset : $offset);
    }

    /**
     * Whether `rest`, what follows a timestamp, is RFC 9557's annotations as the Rust crate takes
     * them: first a time zone, by its name or its offset to the minute, critical or not, and then
     * keys with their values, none of them critical, as none is acted on. A time zone is read and
     * not held against the offset, which alone says the moment.
     */
    private static function annotated(#[SensitiveParameter] string $rest): bool
    {
        $at = 0;
        if ($rest === '') {
            return true;
        }
        if (preg_match('/^\[!?[+-]/', $rest) === 1) {
            if (preg_match('/^\[!?[+-]([0-9]{2})(?::([0-9]{2})|([0-9]{2}))?\]/', $rest, $zone, PREG_UNMATCHED_AS_NULL) !== 1
                || (int) $zone[1] > 25 || (int) ($zone[2] ?? $zone[3] ?? 0) > 59) {
                return false;
            }
            $at = \strlen($zone[0]);
        } elseif (preg_match('/^\[!?' . self::ZONE_PART . '/', $rest, $first) === 1) {
            // A name followed by `=` is a key: there is no time zone, and the key is read below.
            if (substr($rest, \strlen($first[0]), 1) !== '=') {
                if (preg_match('/^\[!?' . self::ZONE_PART . '(?:\/' . self::ZONE_PART . ')*\]/', $rest, $zone) !== 1) {
                    return false;
                }
                $at = \strlen($zone[0]);
            }
        } else {
            return false;
        }
        while ($at < \strlen($rest)) {
            if (preg_match(self::ANNOTATION, substr($rest, $at), $annotation) !== 1 || $annotation[1] === '!') {
                return false;
            }
            $at += \strlen($annotation[0]);
        }

        return true;
    }

    /** The nanoseconds a fraction's digits name, or 0 where it has none. */
    private static function nanos(#[SensitiveParameter] ?string $digits): int
    {
        return (int) str_pad($digits ?? '', 9, '0');
    }
}
