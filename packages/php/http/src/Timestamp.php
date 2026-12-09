<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\Lists;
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
    private const string WRITTEN = '/^([+-][0-9]{6}|[0-9]{4})(-?)([0-9]{2})\2([0-9]{2})[Tt ]'
        . '([0-9]{2})(?:(:?)([0-9]{2})(?:\6([0-9]{2})(?:[.,]([0-9]{1,9}))?)?)?'
        . '(?:[Zz]|([+-])([0-9]{2})(?:(:?)([0-9]{2})(?:\12([0-9]{2})(?:[.,]([0-9]{1,9}))?)?)?)(\[.*)?$/D';

    /** What a part of a time zone's name in an annotation starts with, as RFC 9557 writes one. */
    private const string ZONE_STARTS = '_.ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';

    /** What the rest of a part of a time zone's name is made of. */
    private const string ZONE_GOES_ON = '_.+-0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';

    /** What the key of an annotation starts with. */
    private const string KEY_STARTS = '_abcdefghijklmnopqrstuvwxyz';

    /** What the rest of the key of an annotation is made of. */
    private const string KEY_GOES_ON = '_-0123456789abcdefghijklmnopqrstuvwxyz';

    /** What a value of an annotation is made of; its values are parted by `-`. */
    private const string VALUE = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';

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
            || !self::annotated($found[16] ?? '')) {
            return null;
        }
        // A year with a sign is written in six digits, and no year less than zero is all zeros.
        if ($found[1] === '-000000') {
            return null;
        }
        [$year, $month, $day, $hour, $minute, $second] = array_map(
            intval(...),
            [$found[1], $found[3], $found[4], $found[5], $found[7], $found[8]],
        );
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
        return $seconds < self::EARLIEST || $seconds > self::LATEST ? null : [$seconds, self::nanos($found[9])];
    }

    /**
     * The offset a timestamp's parts name, in seconds east, its fraction of a second rounded: null
     * where it is more than 25:59:59. A `Z` leaves every part of it out, and is no offset at all.
     *
     * @param array<int, ?string> $found
     */
    private static function offset(#[SensitiveParameter] array $found): ?int
    {
        // PHP compares and multiplies a numeric text as the number it writes, and a part left out,
        // which is null, as 0, so the numbers are read only to say what they are.
        // @infection-ignore-all equivalent: PHP reads a numeric text and a null as their numbers here
        [$hours, $minutes, $seconds] = Lists::map(intval(...), [$found[11], $found[13], $found[14]]);
        if ($hours > 25 || $minutes > 59 || $seconds > 59) {
            return null;
        }
        $offset = $hours * 3600 + $minutes * 60 + $seconds + (self::nanos($found[15]) >= 500_000_000 ? 1 : 0);

        return $offset > self::MOST_OFFSET ? null : ($found[10] === '-' ? -$offset : $offset);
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
        if (preg_match('/\A\[!?[+-]/', $rest) === 1) {
            if (preg_match('/\A\[!?[+-]([0-9]{2})(?::?([0-9]{2}))?\]/', $rest, $zone, PREG_UNMATCHED_AS_NULL) !== 1
                || intval($zone[1]) > 25 || intval($zone[2]) > 59) {
                return false;
            }
            $at = \strlen($zone[0]);
        } else {
            $start = str_starts_with($rest, '[!') ? 2 : 1;
            $end = self::zonePart($rest, $start);
            // A name followed by `=` is a key: there is no time zone, and the key is read below.
            if ($end > $start && ($rest[$end] ?? '') !== '=') {
                while (($rest[$end] ?? '') === '/' && ($next = self::zonePart($rest, $end + 1)) > $end + 1) {
                    $end = $next;
                }
                if (($rest[$end] ?? '') !== ']') {
                    return false;
                }
                $at = $end + 1;
            }
        }
        // Anything else that opens with a bracket is read as a key, and refused as none.
        while ($at < \strlen($rest)) {
            $at = self::annotation($rest, $at);
            if ($at === null) {
                return false;
            }
        }

        return true;
    }

    /**
     * Where the part of a time zone's name at byte `at` of `text` ends, or `at` where none starts
     * there. The parts, the keys and the values are read a run of bytes at a time: a pattern that
     * repeats a part takes a frame of PCRE's stack for each, and gives up on some thousands.
     */
    private static function zonePart(#[SensitiveParameter] string $text, int $at): int
    {
        return strspn($text, self::ZONE_STARTS, $at, 1) === 1
            ? $at + 1 + strspn($text, self::ZONE_GOES_ON, $at + 1)
            : $at;
    }

    /**
     * Where the annotation of a key and its values at byte `at` of `text` ends, or null where none
     * starts there or it is critical: a `!` is no start of a key.
     */
    private static function annotation(#[SensitiveParameter] string $text, int $at): ?int
    {
        if (($text[$at] ?? '') !== '[' || strspn($text, self::KEY_STARTS, $at + 1, 1) !== 1) {
            return null;
        }
        $end = $at + 2 + strspn($text, self::KEY_GOES_ON, $at + 2);
        if (($text[$end] ?? '') !== '=') {
            return null;
        }
        // The `=` before the first value, and the `-` before each after it.
        do {
            $value = strspn($text, self::VALUE, $end + 1);
            if ($value === 0) {
                return null;
            }
            $end += 1 + $value;
        } while (($text[$end] ?? '') === '-');

        return ($text[$end] ?? '') === ']' ? $end + 1 : null;
    }

    /** The nanoseconds a fraction's digits name, or 0 where it has none. */
    private static function nanos(#[SensitiveParameter] ?string $digits): int
    {
        return (int) str_pad($digits ?? '', 9, '0');
    }
}
