<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use RuntimeException;

/**
 * The files in `data/`, whose README says what each holds.
 *
 * @internal
 */
final class Data
{
    /** @var array<string, list<string>> */
    private static array $read = [];

    /**
     * The lines of `file`, without the empty one at its end.
     *
     * @return list<string>
     */
    public static function lines(string $file): array
    {
        if (!isset(self::$read[$file])) {
            $text = @file_get_contents(\dirname(__DIR__, 2) . "/data/{$file}");
            $text = \is_string($text) ? $text : throw new RuntimeException("data/{$file} cannot be read");
            self::$read[$file] = explode("\n", rtrim($text, "\n"));
        }

        return self::$read[$file];
    }
}
