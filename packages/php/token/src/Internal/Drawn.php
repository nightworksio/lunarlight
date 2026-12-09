<?php

declare(strict_types=1);

namespace Lunarlight\Token\Internal;

use Lunarlight\Token\Kind;
use Lunarlight\Token\TokenError;
use Random\BrokenRandomEngineError;
use Random\RandomException;
use Random\Randomizer;

/**
 * Random bytes for a nonce or a token, from the host's own source where none is given.
 *
 * @internal
 */
final class Drawn
{
    /**
     * `count` random bytes from `random`.
     *
     * @param positive-int $count
     *
     * @throws TokenError as `unrandom` where the source had none to give: no token is made from a
     *                    weaker one
     */
    public static function bytes(?Randomizer $random, int $count): string
    {
        try {
            return ($random ?? new Randomizer())->getBytes($count);
        } catch (RandomException|BrokenRandomEngineError $failed) {
            throw new TokenError(Kind::Unrandom, $failed->getMessage());
        }
    }
}
