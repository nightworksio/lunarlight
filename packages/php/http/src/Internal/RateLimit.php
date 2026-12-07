<?php

declare(strict_types=1);

namespace Lunarlight\Http\Internal;

use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpDate;
use Lunarlight\Http\Timestamp;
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
            $moment = Timestamp::parse($text) ?? ($date === null ? null : [$date, 0]);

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
}
