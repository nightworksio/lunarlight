<?php

declare(strict_types=1);

namespace Lunarlight\Backoff\Internal;

use Lunarlight\Backoff\Backoff;
use ValueError;

/**
 * The bounds a wait and a draw are held to, which Rust's types hold there.
 *
 * @internal
 */
final class Waits
{
    /** The most a draw is: two bytes, read as a number. */
    public const int MOST_DRAW = 0xFFFF;

    /** @throws ValueError where `wait` is below 0 or above {@see Backoff::MOST} */
    public static function check(int $wait, string $what): void
    {
        if ($wait < 0 || $wait > Backoff::MOST) {
            throw new ValueError("{$what} is a count of milliseconds from 0 to 9007199254740991, not {$wait}");
        }
    }

    /** @throws ValueError where `draw` is not from 0 to 65,535 */
    public static function draw(int $draw): void
    {
        if ($draw < 0 || $draw > self::MOST_DRAW) {
            throw new ValueError("a draw is a number from 0 to 65535, not {$draw}");
        }
    }
}
