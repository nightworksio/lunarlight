<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use DateTimeImmutable;
use DateTimeInterface;
use DateTimeZone;
use SensitiveParameter;
use Stringable;

/**
 * A moment, to the nanosecond: when an issue, a pull request, a commit or a release was made,
 * changed or closed, as a forge writes it.
 *
 * It is read from RFC 3339, with any offset, and written back in UTC as the Rust crate writes it,
 * so every language says the same moment in the same words. `DateTimeImmutable` holds no more than
 * microseconds, and a forge may write nanoseconds.
 */
final readonly class Moment implements Stringable
{
    /** The earliest moment that is read, in seconds since 1970: -009999-01-02T01:59:59Z. */
    private const int EARLIEST = -377_705_023_201;

    /** The latest second that is read, in seconds since 1970: 9999-12-30T22:00:00Z. */
    private const int LATEST = 253_402_207_200;

    /**
     * A date, a time and an offset, as RFC 3339 writes them and as the Rust crate also reads
     * them: a year of four digits or a sign and six, the date's and the time's separators each
     * written throughout or nowhere, `T`, `t` or a space between them, the minutes and the seconds
     * each where what comes before them is, a fraction of up to nine digits after `.` or `,`, and
     * `Z`, `z` or a signed offset of hours, minutes and seconds; and after it, any RFC 9557
     * annotations, which {@see Moment::annotated()} reads.
     */
    private const string WRITTEN = '/^(?:([+-])(\d{6})|(\d{4}))(-?)(\d{2})\4(\d{2})[Tt ](\d{2})(?:(:?)(\d{2})(?:\8(\d{2})(?:[.,](\d{1,9}))?)?)?'
        . '(?:[Zz]|([+-])(\d{2})(?:(:?)(\d{2})(?:\14(\d{2})(?:[.,](\d{1,9}))?)?)?)(\[.*)?$/D';

    /** A part of a time zone's name in an annotation, as RFC 9557 writes one. */
    private const string ZONE_PART = '[_.A-Za-z][_.+\-0-9A-Za-z]*';

    /** An annotation of a key and its values, flagged `!` where it is critical. */
    private const string ANNOTATION = '/^\[(!?)[_a-z][_\-0-9a-z]*=[0-9A-Za-z]+(?:-[0-9A-Za-z]+)*\]/';

    private function __construct(
        /** The whole seconds since 1970 began, in UTC. */
        public int $seconds,
        /** The nanoseconds after them, from 0 to 999 999 999. */
        public int $nanos,
    ) {}

    /**
     * The moment `text` writes, as RFC 3339 does, with any offset; a second of 60 is read as 59.
     * Null where it writes none, or one before -009999-01-02T01:59:59Z or after
     * 9999-12-30T22:00:00.999999999Z.
     */
    public static function parse(#[SensitiveParameter] string $text): ?self
    {
        if (preg_match(self::WRITTEN, $text, $found, PREG_UNMATCHED_AS_NULL) !== 1 || !self::annotated($found[18] ?? '')) {
            return null;
        }
        // A year with a sign is written in six digits, and none of them is a year less than zero.
        $negative = $found[1] === '-';
        $year = $found[3] !== null ? (int) $found[3] : ($negative ? -1 : 1) * (int) $found[2];
        [$month, $day, $hour] = [(int) $found[5], (int) $found[6], (int) $found[7]];
        $minute = (int) ($found[9] ?? 0);
        $written = (int) ($found[10] ?? 0);
        $offset = self::offset($found[12] ?? null, $found[13] ?? null, $found[15] ?? null, $found[16] ?? null, $found[17] ?? null);
        if (
            ($negative && $year === 0) || $offset === null || $year > 9999 || $year < -9999 || $month < 1 || $month > 12
            || $day < 1 || $day > self::daysIn($year, $month) || $hour > 23 || $minute > 59 || $written > 60
        ) {
            return null;
        }
        // A leap second is read as the second before it, as the Rust crate reads one.
        $second = min($written, 59);
        $seconds = self::days($year, $month, $day) * 86_400 + $hour * 3_600 + $minute * 60 + $second - $offset;
        if ($seconds < self::EARLIEST || $seconds > self::LATEST) {
            return null;
        }

        return new self($seconds, (int) str_pad($found[11] ?? '', 9, '0'));
    }

    /** The moment `at` is, to the microsecond it holds. */
    public static function of(DateTimeInterface $at): self
    {
        return new self($at->getTimestamp(), (int) $at->format('u') * 1_000);
    }

    /** The moment, in UTC, to the microsecond: any nanoseconds after it are left out. */
    public function toDateTime(): DateTimeImmutable
    {
        $at = new DateTimeImmutable('@' . $this->seconds, new DateTimeZone('UTC'));

        return $at->modify('+' . intdiv($this->nanos, 1_000) . ' microseconds');
    }

    /**
     * The moment as the Rust crate writes it: RFC 3339 in UTC, `Z` at the end, and the fraction of
     * its second, where it has one, without the zeros at its end.
     */
    public function __toString(): string
    {
        $days = intdiv($this->seconds - self::floorMod($this->seconds, 86_400), 86_400);
        $within = self::floorMod($this->seconds, 86_400);
        [$year, $month, $day] = self::civil($days);
        $written = ($year < 0 ? '-' . str_pad((string) -$year, 6, '0', STR_PAD_LEFT) : str_pad((string) $year, 4, '0', STR_PAD_LEFT))
            . \sprintf('-%02d-%02dT%02d:%02d:%02d', $month, $day, intdiv($within, 3_600), intdiv($within % 3_600, 60), $within % 60);
        $fraction = rtrim(str_pad((string) $this->nanos, 9, '0', STR_PAD_LEFT), '0');

        return $written . ($fraction === '' ? '' : ".{$fraction}") . 'Z';
    }

    /**
     * Whether `rest`, what follows a moment, is RFC 9557's annotations as the Rust crate takes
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

    /** The offset written, in seconds east of UTC, where it is one that is read; none is UTC. */
    private static function offset(#[SensitiveParameter] ?string $sign, #[SensitiveParameter] ?string $hours, #[SensitiveParameter] ?string $minutes, #[SensitiveParameter] ?string $seconds, #[SensitiveParameter] ?string $fraction): ?int
    {
        if ($sign === null || $hours === null) {
            return 0;
        }
        [$hours, $minutes, $seconds] = [(int) $hours, (int) ($minutes ?? 0), (int) ($seconds ?? 0)];
        if ($hours > 25 || $minutes > 59 || $seconds > 59) {
            return null;
        }
        $total = $hours * 3_600 + $minutes * 60 + $seconds + ((int) str_pad($fraction ?? '', 9, '0') >= 500_000_000 ? 1 : 0);
        if ($total > 25 * 3_600 + 59 * 60 + 59) {
            return null;
        }

        return $sign === '-' ? -$total : $total;
    }

    /** How many days `month` of `year` has. */
    private static function daysIn(int $year, int $month): int
    {
        $leap = $year % 4 === 0 && ($year % 100 !== 0 || $year % 400 === 0);

        return match ($month) {
            2 => $leap ? 29 : 28,
            4, 6, 9, 11 => 30,
            default => 31,
        };
    }

    /** The days from 1970-01-01 to the date, in the proleptic Gregorian calendar. */
    private static function days(int $year, int $month, int $day): int
    {
        $year -= $month <= 2 ? 1 : 0;
        $era = intdiv($year >= 0 ? $year : $year - 399, 400);
        $ofEra = $year - $era * 400;
        $ofYear = intdiv(153 * ($month + ($month > 2 ? -3 : 9)) + 2, 5) + $day - 1;

        return $era * 146_097 + $ofEra * 365 + intdiv($ofEra, 4) - intdiv($ofEra, 100) + $ofYear - 719_468;
    }

    /**
     * The date `days` after 1970-01-01.
     *
     * @return array{int, int, int} the year, the month and the day
     */
    private static function civil(int $days): array
    {
        $days += 719_468;
        $era = intdiv($days >= 0 ? $days : $days - 146_096, 146_097);
        $ofEra = $days - $era * 146_097;
        $yearOfEra = intdiv($ofEra - intdiv($ofEra, 1_460) + intdiv($ofEra, 36_524) - intdiv($ofEra, 146_096), 365);
        $ofYear = $ofEra - (365 * $yearOfEra + intdiv($yearOfEra, 4) - intdiv($yearOfEra, 100));
        $shifted = intdiv(5 * $ofYear + 2, 153);
        $month = $shifted < 10 ? $shifted + 3 : $shifted - 9;

        return [$yearOfEra + $era * 400 + ($month <= 2 ? 1 : 0), $month, $ofYear - intdiv(153 * $shifted + 2, 5) + 1];
    }

    /** `value` modulo `by`, from none to less than `by`, whatever the sign of `value`. */
    private static function floorMod(int $value, int $by): int
    {
        return (($value % $by) + $by) % $by;
    }
}
