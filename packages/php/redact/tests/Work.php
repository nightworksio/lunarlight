<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

/** How many bytes the engine has looked at, as `counting.php` counts them. */
final class Work
{
    public static int $bytes = 0;

    /** How many are looked at while `read` runs. */
    public static function of(callable $read): int
    {
        $before = self::$bytes;
        $read();

        return self::$bytes - $before;
    }
}
