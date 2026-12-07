<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Http\Internal\Calendar;
use SensitiveParameter;

/**
 * An RFC 3339 timestamp, read as the Rust crate `lunarlight-http` reads one, to the nanosecond.
 *
 * A service writes a moment this way in a rate limit's reset, and an API in its answers, so every
 * package that reads one reads it here and reads it alike. A moment is held as two integers, the
 * seconds since 1970 and the nanoseconds after them, because a float holds no nanoseconds this far
 * from 1970 and `DateTimeImmutable` holds no more than microseconds.
 */
final class Timestamp
{
    /**
     * The earliest moment that is read, in seconds since 1970, as the Rust crate's timestamps hold
     * one: -009999-01-02T01:59:59Z.
     */
    public const int EARLIEST = -377_705_023_201;

    /** The last second that is read, as the Rust crate's timestamps hold one: 9999-12-30T22:00:00Z. */
    public const int LATEST = Calendar::LAST;

    /** The most an offset may be, in seconds: 25:59:59. */
    private const int MOST_OFFSET = 93_599;

    /**
     * A timestamp as RFC 3339 writes it, with what ISO 8601 also allows of it as the Rust crate
     * reads one: a year of six digits after a sign, the date and the time without their
     * separators, a space or a `t` between them, the time to the hour or the minute alone, a comma
     * before the fraction, and an offset to the hour or the second; and after it, any RFC 9557
     * annotations, which {@see Timestamp::annotated()} reads.
     */
    private const string WRITTEN = '/^(?:([+-])([0-9]{6})|([0-9]{4}))(-?)([0-9]{2})\4([0-9]{2})[Tt ]'
        . '([0-9]{2})(?:(:?)([0-9]{2})(?:\8([0-9]{2})(?:[.,]([0-9]{1,9}))?)?)?'
        . '(?:([Zz])|([+-])([0-9]{2})(?:(:?)([0-9]{2})(?:\15([0-9]{2})(?:[.,]([0-9]{1,9}))?)?)?)(\[.*)?$/D';

    /** A part of a time zone's name in an annotation, as RFC 9557 writes one. */
    private const string ZONE_PART = '[_.A-Za-z][_.+\-0-9A-Za-z]*';

    /** An annotation of a key and its values, flagged `!` where it is critical. */
    private const string ANNOTATION = '/^\[(!?)[_a-z][_\-0-9a-z]*=[0-9A-Za-z]+(?:-[0-9A-Za-z]+)*\]/';

    /**
     * The moment `text` names, as its seconds since 1970 and the nanoseconds after them, from 0 to
     * 999 999 999. A second of 60, a leap second, is read as 59, as the Rust crate reads one. Null
     * where it names none with an offset, or one before {@see Timestamp::EARLIEST} or after the
     * last nanosecond of {@see Timestamp::LATEST}.
     *
     * @return ?array{int, int}
     */
    public static function parse(#[SensitiveParameter] string $text): ?array
    {
        if (preg_match(self::WRITTEN, $text, $found, PREG_UNMATCHED_AS_NULL) !== 1
            || !self::annotated($found[19] ?? '')) {
            return null;
        }
        $year = $found[1] === null ? (int) $found[3] : (int) $found[2];
        if ($found[1] === '-') {
            // A year with a sign is written in six digits, and none of them is a year less than zero.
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

        // A year of six digits may be far past either end, and is not read: the Rust crate holds no
        // such moment.
        return $seconds < self::EARLIEST || $seconds > self::LATEST ? null : [$seconds, self::nanos($found[11])];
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
