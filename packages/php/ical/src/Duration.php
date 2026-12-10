<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

use InvalidArgumentException;
use Override;
use SensitiveParameter;
use Stringable;

/**
 * How long something lasts, as RFC 5545 writes it: a number of days, which are days on a wall
 * clock and so may be 23 or 25 hours long across a change of the clocks, and a number of seconds,
 * which are exact.
 *
 * One length has one spelling, which {@see Duration::__toString()} writes: weeks where it is whole
 * weeks and nothing else, then days, then hours, minutes and seconds, and `PT0S` for none. Hours
 * are never made days, as a day is not always 24 hours. Each count is at most what a Rust `u32`
 * holds, as in the crate.
 */
final readonly class Duration implements Stringable
{
    /** The most days, and the most seconds, a length counts: what a Rust `u32` holds. */
    private const int MOST = 4_294_967_295;

    /** RFC 5545's `dur-value`, its letters in either case: the sign, the weeks, the days, and the part after `T`. */
    private const string FORM = '/^([+-]?)P(?:(\d+)W|(?:(\d+)D)?(T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?)$/iD';

    /** Whether it runs back from where it is measured from. */
    public bool $negative;

    /** @throws InvalidArgumentException where a count is negative or past what is counted */
    public function __construct(
        bool $negative,
        /** Its days, each a day on a wall clock. */
        public int $days,
        /** Its seconds beside its days, which may be more than a day's. */
        public int $seconds,
    ) {
        if ($days < 0 || $seconds < 0 || $days > self::MOST || $seconds > self::MOST) {
            throw new InvalidArgumentException('a length counts from 0 to 4294967295 days and seconds');
        }
        $this->negative = $negative && ($days !== 0 || $seconds !== 0);
    }

    /**
     * The length `text` writes, RFC 5545's `dur-value`: `[+|-]P`, then weeks alone, or days, a `T`
     * and hours, minutes and seconds, each of those after the `T` optional but one, in that order.
     * Letters are read in either case. `null` where it is not one, or past what is counted.
     */
    public static function parse(#[SensitiveParameter] string $text): ?self
    {
        $matched = preg_match(self::FORM, $text, $found);
        if ($matched !== 1) {
            return null;
        }
        [, $sign, $weeks, $days, $time, $hours, $minutes, $seconds] = $found + array_fill(0, 8, '');
        if ($weeks === '' && $days === '' && $time === '' || $time !== '' && $hours . $minutes . $seconds === '') {
            return null;
        }
        $dayCount = $weeks !== '' ? self::counted($weeks, 7) : self::counted($days, 1);
        $total = 0;
        foreach ([[$hours, 3600], [$minutes, 60], [$seconds, 1]] as [$digits, $size]) {
            $part = self::counted($digits, $size);
            if ($part === null || $total + $part > self::MOST) {
                return null;
            }
            $total += $part;
        }

        return $dayCount === null ? null : new self($sign === '-', $dayCount, $total);
    }

    /** `digits` times `size`, 0 where there are none, or `null` past what is counted. */
    private static function counted(#[SensitiveParameter] string $digits, int $size): ?int
    {
        $digits = ltrim($digits, '0');
        if (\strlen($digits) > 10) {
            return null;
        }
        $value = (int) $digits * $size;

        return $value > self::MOST ? null : $value;
    }

    /** `-P1DT2H30M`, `P2W`, `PT0S`: the one spelling of the length. */
    #[Override]
    public function __toString(): string
    {
        $written = ($this->negative ? '-' : '') . 'P';
        if ($this->seconds === 0 && $this->days !== 0 && $this->days % 7 === 0) {
            return $written . intdiv($this->days, 7) . 'W';
        }
        if ($this->days !== 0) {
            $written .= "{$this->days}D";
        }
        if ($this->seconds === 0 && $this->days !== 0) {
            return $written;
        }
        $hours = intdiv($this->seconds, 3600);
        $minutes = intdiv($this->seconds % 3600, 60);
        $seconds = $this->seconds % 60;

        return $written . 'T' . ($hours !== 0 ? "{$hours}H" : '') . ($minutes !== 0 ? "{$minutes}M" : '')
            . ($seconds !== 0 || $this->seconds === 0 ? "{$seconds}S" : '');
    }
}
