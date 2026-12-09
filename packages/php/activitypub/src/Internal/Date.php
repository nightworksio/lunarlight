<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

use DateTimeImmutable;
use DateTimeZone;
use RangeException;
use SensitiveParameter;

/**
 * A request's `Date`, read as RFC 2822 writes one and as the signature's reader (jiff's) reads it,
 * which holds a weekday against its date, and written as HTTP writes one.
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

    private int $at = 0;

    private function __construct(#[SensitiveParameter] private readonly string $text) {}

    /**
     * The moment the RFC 2822 date `text` names, in milliseconds since 1970, or nothing where it
     * names none: a weekday that agrees with the date where there is one, a year of two digits
     * read as 2000 to 2049 or 1950 to 1999, seconds where they are written, a zone as `+hhmm` or
     * by an obsolete name, and a comment after it.
     */
    public static function rfc2822(#[SensitiveParameter] string $text): ?int
    {
        try {
            return new self($text)->read();
        } catch (RangeException) {
            return null;
        }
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

    /** The number the next `count` characters write, all of them digits. */
    private function digits(int $count): int
    {
        $digits = substr($this->text, $this->at, $count);
        $this->at += $count;
        if (\strlen($digits) !== $count || !ctype_digit($digits)) {
            throw new RangeException();
        }

        return (int) $digits;
    }

    /** The number the next `count` characters write, at most `most`. */
    private function number(int $count, int $most): int
    {
        $number = $this->digits($count);
        if ($number > $most) {
            throw new RangeException();
        }

        return $number;
    }

    /**
     * Which of `names` the next three letters are, in any case.
     *
     * @param list<string> $names
     */
    private function name(#[SensitiveParameter] array $names): int
    {
        $three = substr($this->text, $this->at, 3);
        // strtolower changes ASCII letters alone, so a name found is three letters as written.
        $found = array_search(strtolower($three), $names, true);
        if ($found === false) {
            throw new RangeException();
        }
        $this->at += 3;

        return $found;
    }

    private function expect(#[SensitiveParameter] string $character): void
    {
        if (!str_starts_with($this->rest(), $character)) {
            throw new RangeException();
        }
        ++$this->at;
    }

    /**
     * The date, read from its start. A text too short for a part is refused where that part is
     * read, and a number out of its range where the date it would make is checked: a day of 0 or
     * past the month's last, or an hour past 23, moves the date to another day.
     */
    private function read(): int
    {
        $this->space();
        $weekday = null;
        if (preg_match('/^[0-9]/', $this->rest()) !== 1) {
            $weekday = $this->name(self::WEEKDAYS);
            $this->space();
            $this->expect(',');
            $this->space();
        }
        $day = $this->digits(preg_match('/^[0-9]{2}/', $this->rest()) === 1 ? 2 : 1);
        $this->needSpace();
        $month = $this->name(self::MONTHS);
        $this->needSpace();
        $digits = strspn($this->text, '0123456789', $this->at, 4);
        if ($digits < 2) {
            throw new RangeException();
        }
        $written = $this->digits($digits);
        $year = match (true) {
            $digits === 4 => $written,
            $digits === 2 && $written <= 49 => $written + 2000,
            default => $written + 1900,
        };
        $this->needSpace();
        $hour = $this->digits(2);
        $this->space();
        $this->expect(':');
        $this->space();
        $minute = $this->number(2, 59);
        $second = 0;
        $spaced = $this->space();
        if (str_starts_with($this->rest(), ':')) {
            $this->expect(':');
            $this->space();
            $second = min($this->number(2, 60), 59);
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
            $hours = $this->number(2, 25);
            $minutes = $this->number(2, 59);

            return ($sign === '-' ? -1 : 1) * ($hours * 60 + $minutes);
        }
        $name = strtolower(substr($this->text, $this->at, min(5, strcspn($this->text, " \t\n\f\r", $this->at))));
        $this->at += \strlen($name);
        if (\array_key_exists($name, self::ZONES)) {
            return self::ZONES[$name] * 60;
        }
        // A military zone, or any other name of letters, is read as UTC, as RFC 2822 asks.
        if (preg_match('/^(?:[a-ik-z]|[a-z]{3,})\z/', $name) === 1) {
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
