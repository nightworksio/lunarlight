<?php

declare(strict_types=1);

namespace Lunarlight\Units\Internal;

/**
 * `a × b ÷ c` in whole numbers, worked without a product PHP's integer cannot hold, so that a size is
 * rounded as the Rust crate rounds it in 128 bits and never in floating point, into which PHP turns an
 * integer that overflows.
 *
 * @internal
 */
final class Exact
{
    /**
     * `a × b ÷ c`, rounded to the nearest whole number, a half up.
     *
     * `a` and `b` are counts, none below 0, and `c` is from 1 to 2⁶¹. The product is taken a bit of
     * `b` at a time, as a quotient and a remainder of `c`: each quotient that is read is at most the
     * answer and each remainder less than `c`, so nothing read passes PHP's integer where the answer
     * does not, and twice a remainder does not either.
     *
     * @param positive-int $c
     */
    public static function rounded(int $a, int $b, int $c): int
    {
        // `a × 2ⁱ ÷ c` for each bit `i` of `b`, from the lowest, as a quotient and a remainder.
        $quotient = intdiv($a, $c);
        $remainder = $a % $c;
        $sum = 0;
        $left = 0;
        for ($bits = $b; $bits > 0; $bits >>= 1) {
            if (($bits & 1) === 1) {
                $sum += $quotient;
                $left += $remainder;
                $sum += intdiv($left, $c);
                $left %= $c;
            }
            // The doubling after the highest bit is never read.
            $quotient *= 2;
            $remainder *= 2;
            $quotient += intdiv($remainder, $c);
            $remainder %= $c;
        }

        return $left * 2 >= $c ? $sum + 1 : $sum;
    }
}
