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
        return new self($at->getTimestamp(), $at->getMicrosecond() * 1_000);
    }

    /** The moment, in UTC, to the microsecond: any nanoseconds after it are left out. */
    public function toDateTime(): DateTimeImmutable
    {
        return new DateTimeImmutable(
            '@' . $this->seconds,
            new DateTimeZone('UTC'),
        )->setMicrosecond(intdiv($this->nanos, 1_000));
    }

    /**
     * The moment as the Rust crate writes it: RFC 3339 in UTC, `Z` at the end, and the fraction of
     * its second, where it has one, without the zeros at its end.
     */
    public function __toString(): string
    {
        $at = new DateTimeImmutable('@' . $this->seconds);
        // PHP writes a year before the first with its sign and four digits; RFC 3339 extended, six.
        $year = $at->format('Y');
        $year = str_starts_with($year, '-') ? '-' . str_pad(substr($year, 1), 6, '0', STR_PAD_LEFT) : $year;
        $fraction = rtrim(str_pad((string) $this->nanos, 9, '0', STR_PAD_LEFT), '0');

        return $year . $at->format('-m-d\\TH:i:s') . ($fraction === '' ? '' : ".{$fraction}") . 'Z';
    }
}
