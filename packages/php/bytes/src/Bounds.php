<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use InvalidArgumentException;

/**
 * The bounds a reader's `Limits` holds, each a count as Rust's `usize` is.
 *
 * @internal
 */
final class Bounds
{
    /**
     * Refuses any of `bounds` that is negative, where it is set, so that none is read as a limit
     * that every text passes or none does.
     *
     * @throws InvalidArgumentException where one is negative
     */
    public static function counts(int ...$bounds): void
    {
        foreach ($bounds as $bound) {
            self::count($bound);
        }
    }

    /**
     * `bound`, where it is a count, as {@see Bounds::counts()} holds one.
     *
     * @return int<0, max>
     *
     * @throws InvalidArgumentException where it is negative
     */
    public static function count(int $bound): int
    {
        if ($bound < 0) {
            throw new InvalidArgumentException("a limit is a count, not {$bound}");
        }

        return $bound;
    }
}
