<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

use Lunarlight\Backoff\Internal\Waits;
use Random\RandomException;
use Random\Randomizer;
use ValueError;

/** The draw every spread is worked out from, and the share of a wait a draw is. */
final class Draw
{
    /**
     * Two random bytes from `random`, the host's own where none is given, read as a big-endian
     * number from 0 to 65,535; or null where the host has none to give: a draw only spreads a
     * wait, so a caller that cannot draw waits all of it rather than stopping.
     */
    public static function of(?Randomizer $random = null): ?int
    {
        try {
            $bytes = ($random ?? new Randomizer())->getBytes(2);
        } catch (RandomException) {
            return null;
        }

        return \ord($bytes[0]) << 8 | \ord($bytes[1]);
    }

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
