<?php

declare(strict_types=1);

namespace KitFixture;

/** The one function of the project kit.yml holds the kit to. */
final class Sum
{
    /** The sum of `$a` and `$b`, which the caller will recieve. */
    public static function of(int $a, int $b): int
    {
        return $a + $b;
    }
}
