<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Internal;

use RuntimeException;

/**
 * The files in `data/`, whose README says what each holds.
 *
 * A file that cannot be read is an error, never an empty file: read as empty, every subtag would
 * be unregistered and nothing likely, and a tag would be refused for what the package lacks.
 *
 * @internal
 */
final class Data
{
    /** The text of the file `data/{name}.txt`. */
    public static function text(string $name): string
    {
        $text = @file_get_contents(\dirname(__DIR__, 2) . "/data/{$name}.txt");

        return \is_string($text) ? $text : throw new RuntimeException("data/{$name}.txt cannot be read");
    }
}
