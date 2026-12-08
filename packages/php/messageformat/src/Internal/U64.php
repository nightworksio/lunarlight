<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * 64-bit unsigned numbers, as C's `unsigned long` is where it has 64 bits: `+`, `-` and `*`
 * wrap around. PHP has signed integers alone, which become floats where they would overflow,
 * so a number is held as the 64 bits of a PHP integer and reckoned with in pieces that cannot
 * overflow: halves of 32 bits for a sum, and quarters of 16 for a product. It needs a PHP whose
 * integers have 64 bits.
 *
 * @internal
 */
final class U64
{
    /** The largest, in decimal. */
    public const string MOST = '18446744073709551615';

    private const int HALF = 0xFFFFFFFF;

    private const int QUARTER = 0xFFFF;

    /** The number `digits` writes in decimal, or nothing where it is past 64 bits. */
    public static function read(#[SensitiveParameter] string $digits): ?int
    {
        $digits = ltrim($digits, '0');
        if (
            \strlen($digits) > \strlen(self::MOST)
            || (\strlen($digits) === \strlen(self::MOST) && strcmp($digits, self::MOST) > 0)
        ) {
            return null;
        }
        $number = 0;
        foreach (str_split($digits) as $digit) {
            $number = self::add(self::multiply($number, 10), (int) $digit);
        }

        return $number;
    }

    /** The number in decimal. */
    public static function write(int $number): string
    {
        if ($number >= 0) {
            return (string) $number;
        }

        return self::divide($number, 10) . self::remainder($number, 10);
    }

    public static function add(int $a, int $b): int
    {
        $low = ($a & self::HALF) + ($b & self::HALF);
        $high = (($a >> 32) & self::HALF) + (($b >> 32) & self::HALF) + ($low >> 32);

        return (($high & self::HALF) << 32) | ($low & self::HALF);
    }

    public static function subtract(int $a, int $b): int
    {
        return self::add($a, self::add(~$b, 1));
    }

    public static function multiply(int $a, int $b): int
    {
        $x = [$a & self::QUARTER, ($a >> 16) & self::QUARTER, ($a >> 32) & self::QUARTER, ($a >> 48) & self::QUARTER];
        $y = [$b & self::QUARTER, ($b >> 16) & self::QUARTER, ($b >> 32) & self::QUARTER, ($b >> 48) & self::QUARTER];
        $product = 0;
        $carry = 0;
        for ($k = 0; $k < 4; ++$k) {
            $sum = $carry;
            for ($i = 0; $i <= $k; ++$i) {
                $sum += $x[$i] * $y[$k - $i];
            }
            $product |= ($sum & self::QUARTER) << (16 * $k);
            $carry = $sum >> 16;
        }

        return $product;
    }

    /** -1, 0 or 1, as `a` is below, at or above `b`. */
    public static function compare(int $a, int $b): int
    {
        return ($a ^ \PHP_INT_MIN) <=> ($b ^ \PHP_INT_MIN);
    }

    /** `a` divided by `b`, which is not 0, rounded down. */
    public static function divide(int $a, int $b): int
    {
        return self::divided($a, $b)[0];
    }

    /** What is left of `a` after it is divided by `b`, which is not 0. */
    public static function remainder(int $a, int $b): int
    {
        return self::divided($a, $b)[1];
    }

    /** @return array{int, int} the quotient and the remainder */
    private static function divided(int $a, int $b): array
    {
        if ($b < 0) {
            // A divisor of 2^63 or more goes into a number once at most.
            return self::compare($a, $b) >= 0 ? [1, self::subtract($a, $b)] : [0, $a];
        }
        if ($a >= 0) {
            return [intdiv($a, $b), $a % $b];
        }
        // Half of the number is a PHP integer: twice its quotient is the quotient, or one less.
        $quotient = intdiv(($a >> 1) & \PHP_INT_MAX, $b) << 1;
        $rest = self::subtract($a, self::multiply($quotient, $b));
        if (self::compare($rest, $b) >= 0) {
            return [$quotient + 1, self::subtract($rest, $b)];
        }

        return [$quotient, $rest];
    }
}
