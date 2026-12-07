<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

use DateTimeImmutable;
use DateTimeZone;
use RangeException;

/**
 * Dates as HTTP and RFC 2822 write them, read as the Rust crate's reader (jiff's) reads them.
 *
 * A reader of a date goes from its start, and throws where the text is not one.
 *
 * @internal
 */
final class Date
{
    private const array WEEKDAYS = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'];
    private const array MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
    private const array ZONES = [
        'ut' => 0,
        'gmt' => 0,
        'z' => 0,
        'est' => -5,
        'edt' => -4,
        'cst' => -6,
        'cdt' => -5,
        'mst' => -7,
        'mdt' => -6,
        'pst' => -8,
        'pdt' => -7,
    ];
    private const array HTTP_WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

    private int $at = 0;

    private function __construct(private readonly string $text) {}

    /**
     * The moment the RFC 2822 date `text` names, in milliseconds since 1970, or nothing where it
     * names none: a weekday that agrees with the date where there is one, a year of two digits
     * read as 2000 to 2049 or 1950 to 1999, seconds where they are written, a zone as `+hhmm` or
     * by an obsolete name, and a comment after it.
     */
    public static function rfc2822(string $text): ?int
    {
        try {
            return new self($text)->read();
        } catch (RangeException) {
            return null;
        }
    }

    /**
     * The moment the HTTP date `text` names (RFC 9110), as `Date` and `Retry-After` write it, in
     * milliseconds since 1970: read as RFC 2822 reads it, with a weekday HTTP spells, which is not
     * held against the date.
     */
    public static function http(string $text): ?int
    {
        $trimmed = trim($text, " \t");
        if (\strlen($trimmed) > 64) {
            return null;
        }
        $comma = strpos($trimmed, ',');
        if ($comma === false) {
            return self::rfc2822($trimmed);
        }
        $date = substr($trimmed, $comma + 1);
        if (!\in_array(substr($trimmed, 0, $comma), self::HTTP_WEEKDAYS, true) || str_contains($date, ',')) {
            return null;
        }

        return self::rfc2822(ltrim($date, " \t"));
    }

    /** `at` as HTTP writes a date: `Fri, 15 Jan 2027 08:00:00 GMT`. */
    public static function written(DateTimeImmutable $at): string
    {
        return $at->setTimezone(new DateTimeZone('UTC'))->format('D, d M Y H:i:s \G\M\T');
    }

    private function rest(): string
    {
        return substr($this->text, $this->at);
    }

    /** Passes over white space, and says whether there was any. */
    private function space(): bool
    {
        $start = $this->at;
        $this->at += strspn($this->text, " \t\n\f\r", $this->at);

        return $this->at > $start;
    }

    /** White space, which must be there. */
    private function needSpace(): void
    {
        if (!$this->space()) {
            throw new RangeException();
        }
    }

    /** The number the next `count` characters write, from `least` to `most`. */
    private function number(int $count, int $least, int $most): int
    {
        $digits = substr($this->text, $this->at, $count);
        $this->at += $count;
        if (\strlen($digits) !== $count || !ctype_digit($digits) || (int) $digits < $least || (int) $digits > $most) {
            throw new RangeException();
        }

        return (int) $digits;
    }

    /**
     * Which of `names` the next three letters are, in any case.
     *
     * @param list<string> $names
     */
    private function name(array $names): int
    {
        $three = substr($this->text, $this->at, 3);
        $found = array_search(strtolower($three), $names, true);
        if ($found === false || preg_match('/^[a-zA-Z]{3}$/D', $three) !== 1) {
            throw new RangeException();
        }
        $this->at += 3;

        return $found;
    }

    private function expect(string $character): void
    {
        if (!str_starts_with($this->rest(), $character)) {
            throw new RangeException();
        }
        ++$this->at;
    }

    private function read(): int
    {
        if ($this->text === '') {
            throw new RangeException();
        }
        $this->space();
        $weekday = null;
        if (preg_match('/^[0-9]/', $this->rest()) !== 1) {
            if (\strlen($this->rest()) < 4) {
                throw new RangeException();
            }
            $weekday = $this->name(self::WEEKDAYS);
            $this->space();
            $this->expect(',');
            $this->space();
        }
        $day = $this->number(preg_match('/^[0-9]{2}/', $this->rest()) === 1 ? 2 : 1, 1, 31);
        $this->needSpace();
        if (\strlen($this->rest()) < 3) {
            throw new RangeException();
        }
        $month = $this->name(self::MONTHS);
        $this->needSpace();
        $digits = strspn($this->text, '0123456789', $this->at, 4);
        if ($digits < 2) {
            throw new RangeException();
        }
        $written = $this->number($digits, 0, 9999);
        $year = match (true) {
            $digits === 4 => $written,
            $digits === 2 && $written <= 49 => $written + 2000,
            default => $written + 1900,
        };
        $this->needSpace();
        $hour = $this->number(2, 0, 23);
        $this->space();
        $this->expect(':');
        $this->space();
        $minute = $this->number(2, 0, 59);
        $second = 0;
        $spaced = $this->space();
        if (str_starts_with($this->rest(), ':')) {
            $this->expect(':');
            $this->space();
            $second = min($this->number(2, 0, 60), 59);
            $this->needSpace();
        } elseif (!$spaced) {
            throw new RangeException();
        }
        $date = new DateTimeImmutable('@0')->setDate($year, $month + 1, $day)->setTime($hour, $minute, $second);
        if ((int) $date->format('j') !== $day || ($weekday !== null && (int) $date->format('w') !== $weekday)) {
            throw new RangeException();
        }
        $offset = $this->zone();
        $this->space();
        $this->comment();
        if ($this->rest() !== '') {
            throw new RangeException();
        }

        return ($date->getTimestamp() - $offset * 60) * 1000;
    }

    /** The zone's offset from UTC, in minutes. */
    private function zone(): int
    {
        $sign = $this->text[$this->at] ?? '';
        if ($sign === '+' || $sign === '-') {
            ++$this->at;
            $hours = $this->number(2, 0, 25);
            $minutes = $this->number(2, 0, 59);

            return ($sign === '-' ? -1 : 1) * ($hours * 60 + $minutes);
        }
        $name = strtolower(substr($this->text, $this->at, min(5, strcspn($this->text, " \t\n\f\r", $this->at))));
        $this->at += \strlen($name);
        if (\array_key_exists($name, self::ZONES)) {
            return self::ZONES[$name] * 60;
        }
        // A military zone, or any other name of letters, is read as UTC, as RFC 2822 asks.
        if (preg_match('/^(?:[a-ik-z]|[a-z]{3,})$/D', $name) === 1) {
            return 0;
        }

        throw new RangeException();
    }

    /** Passes over a comment, in parentheses that may nest, and the space after it. */
    private function comment(): void
    {
        if (!str_starts_with($this->rest(), '(')) {
            return;
        }
        ++$this->at;
        $depth = 1;
        $escaped = false;
        $length = \strlen($this->text);
        while ($depth > 0 && $this->at < $length) {
            $character = $this->text[$this->at];
            ++$this->at;
            if ($escaped) {
                $escaped = false;
            } elseif ($character === '\\') {
                $escaped = true;
            } elseif ($character === ')') {
                --$depth;
            } elseif ($character === '(') {
                ++$depth;
            }
        }
        if ($depth > 0) {
            throw new RangeException();
        }
        $this->space();
    }
}
