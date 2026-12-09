<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

use Closure;
use RuntimeException;

/**
 * Random bytes a vector says were drawn, handed out again in order, so that what draws them, a
 * message key or a salt, comes out as the vector wrote it.
 */
final class Drawn
{
    /**
     * What hands out `bytes` in order, as many as it is asked for each time, and throws once fewer
     * are left than it is asked for, as a source that gives none does.
     *
     * @return Closure(int): string
     */
    public static function of(string $bytes): Closure
    {
        return static function (int $count) use (&$bytes): string {
            if (\strlen($bytes) < $count) {
                throw new RuntimeException('no more bytes were drawn');
            }
            $drawn = substr($bytes, 0, $count);
            $bytes = substr($bytes, $count);

            return $drawn;
        };
    }
}
