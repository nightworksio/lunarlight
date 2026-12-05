<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

use RuntimeException;

/** Reading files, where one that cannot be read is an error and not `false`. */
final class Files
{
    public static function read(string $path): string
    {
        $text = is_file($path) ? file_get_contents($path) : false;
        if ($text === false) {
            throw new RuntimeException("{$path} cannot be read");
        }

        return $text;
    }

    /** @return list<string> */
    public static function matching(string $pattern): array
    {
        $paths = glob($pattern);

        return $paths === false || $paths === [] ? throw new RuntimeException("there is no {$pattern}") : $paths;
    }

    public static function repository(string $path): string
    {
        return \dirname(__DIR__, 4) . '/' . $path;
    }
}
