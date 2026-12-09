<?php

declare(strict_types=1);

namespace KitFixture;

/** A function no test runs. */
final class Difference
{
    /** What is left of `$a` after `$b`. */
    public static function of(int $a, int $b): int
    {
        return $a - $b;
    }
}
