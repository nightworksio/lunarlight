<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * Whole numbers of any length, written in decimal, as the Rust engine adds them in 128 bits.
 *
 * @internal
 */
final class Digits
{
    /** The largest 128-bit signed integer. */
    private const string MOST = '170141183460469231731687303715884105727';

    /** The smallest, without its sign. */
    private const string LEAST = '170141183460469231731687303715884105728';

    /**
     * The sum of two whole numbers, each with or without a `-` and with zeros before it, or
     * nothing where either or the sum is not a 128-bit integer.
     */
    public static function sum(#[SensitiveParameter] string $first, #[SensitiveParameter] string $second): ?string
    {
        [$a, $b] = [self::read($first), self::read($second)];
        if ($a === null || $b === null) {
            return null;
        }
        if ($a[0] === $b[0]) {
            $sum = [$a[0], self::add($a[1], $b[1])];
        } elseif (self::compare($a[1], $b[1]) >= 0) {
            $sum = [$a[0], self::subtract($a[1], $b[1])];
        } else {
            $sum = [$b[0], self::subtract($b[1], $a[1])];
        }
        if ($sum[1] === '0' || !self::fits($sum[0], $sum[1])) {
            return $sum[1] === '0' ? '0' : null;
        }

        return ($sum[0] ? '-' : '') . $sum[1];
    }

    /** @return ?array{bool, string} whether it is below zero, and its digits without zeros before them */
    private static function read(#[SensitiveParameter] string $number): ?array
    {
        $negative = str_starts_with($number, '-');
        $digits = ltrim(ltrim($number, '-'), '0');
        $digits = $digits === '' ? '0' : $digits;

        return self::fits($negative, $digits) ? [$negative, $digits] : null;
    }

    private static function fits(bool $negative, #[SensitiveParameter] string $digits): bool
    {
        return self::compare($digits, $negative ? self::LEAST : self::MOST) <= 0;
    }

    private static function compare(#[SensitiveParameter] string $a, #[SensitiveParameter] string $b): int
    {
        return \strlen($a) === \strlen($b) ? strcmp($a, $b) <=> 0 : \strlen($a) <=> \strlen($b);
    }

    private static function add(#[SensitiveParameter] string $a, #[SensitiveParameter] string $b): string
    {
        $sum = '';
        $carry = 0;
        for ($at = 1; $at <= max(\strlen($a), \strlen($b)); ++$at) {
            $digit = (int) ($a[-$at] ?? 0) + (int) ($b[-$at] ?? 0) + $carry;
            $sum = ($digit % 10) . $sum;
            $carry = intdiv($digit, 10);
        }

        $sum = ltrim($carry . $sum, '0');

        return $sum === '' ? '0' : $sum;
    }

    /** `a` less `b`, which is not more than it. */
    private static function subtract(#[SensitiveParameter] string $a, #[SensitiveParameter] string $b): string
    {
        $difference = '';
        $borrow = 0;
        for ($at = 1; $at <= \strlen($a); ++$at) {
            $digit = (int) $a[-$at] - (int) ($b[-$at] ?? 0) - $borrow;
            $borrow = $digit < 0 ? 1 : 0;
            $difference = ($digit + 10 * $borrow) . $difference;
        }

        $difference = ltrim($difference, '0');

        return $difference === '' ? '0' : $difference;
    }
}
