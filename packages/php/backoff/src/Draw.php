<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

use Lunarlight\Backoff\Internal\Waits;
use ValueError;

/**
 * The share of a wait a draw is. The draw is the caller's: two random bytes read as a big-endian
 * number, so the rule needs no source of its own.
 */
final class Draw
{
    /**
     * The share of `whole` milliseconds that `draw` is of 65,536, rounded down: from nothing for a
     * draw of 0 to just short of all of it for one of 65,535.
     *
     * @throws ValueError where `whole` is below 0 or above {@see Backoff::MOST}, or `draw` is not
     *                    from 0 to 65,535
     */
    public static function share(int $whole, int $draw): int
    {
        Waits::check($whole, 'the whole');
        Waits::draw($draw);
        // `whole × draw` passes 64 bits for a long wait, so it is worked out in two parts that
        // do not: the multiples of 65,536, and what is left of them.
        $multiples = $whole >> 16;
        $left = $whole & 0xFFFF;

        return $multiples * $draw + ($left * $draw >> 16);
    }
}
