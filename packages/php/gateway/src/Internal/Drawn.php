<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Internal;

use Random\RandomException;
use Random\Randomizer;

/**
 * The draw a session spreads its waits by, as the Rust crate takes it from `lunarlight-rand`.
 *
 * @internal
 */
final class Drawn
{
    /**
     * Two random bytes from `random`, the host's own where none is given, read as a big-endian
     * number from 0 to 65,535; or null where the host has none to give: a draw only spreads a
     * wait, so a session that cannot draw waits all of it rather than stopping.
     */
    public static function of(?Randomizer $random): ?int
    {
        try {
            $bytes = ($random ?? new Randomizer())->getBytes(2);
        } catch (RandomException) {
            return null;
        }

        return \ord($bytes[0]) << 8 | \ord($bytes[1]);
    }
}
