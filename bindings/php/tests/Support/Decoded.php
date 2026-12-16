<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use RuntimeException;

/** The bytes a vector writes in base64, base64url or hex, which a vector that writes none is wrong to. */
final class Decoded
{
    public static function base64(string $base64): string
    {
        $bytes = base64_decode($base64, true);

        return $bytes === false ? throw new RuntimeException("{$base64} is no base64") : $bytes;
    }

    public static function base64url(string $base64url): string
    {
        return self::base64(strtr($base64url, '-_', '+/'));
    }

    public static function hex(string $hex): string
    {
        $bytes = hex2bin($hex);

        return $bytes === false ? throw new RuntimeException("{$hex} is no hex") : $bytes;
    }
}
