<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use DateTimeImmutable;
use DateTimeInterface;
use DateTimeZone;
use Lunarlight\Http\Timestamp;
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
    private function __construct(
        /** The whole seconds since 1970 began, in UTC. */
        public int $seconds,
        /** The nanoseconds after them, from 0 to 999 999 999. */
        public int $nanos,
    ) {}

    /**
     * The moment `text` writes, as RFC 3339 does, with any offset, read by
     * {@see Timestamp::parse()}, as every package reads one; a second of 60 is read as 59. Null
     * where it writes none, or one before -009999-01-02T01:59:59Z or after
     * 9999-12-30T22:00:00.999999999Z.
     */
    public static function parse(#[SensitiveParameter] string $text): ?self
    {
        $read = Timestamp::parse($text);

        return $read === null ? null : new self(...$read);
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
