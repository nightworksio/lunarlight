<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Tests;

use Lunarlight\Tools\Files;

/** The files of `vectors/statement`, for a test that changes one in a place the vectors do not. */
final class Cases
{
    /** The bytes of the vector file at `path`, below `vectors/statement/`. */
    public static function file(string $path): string
    {
        return Files::read(Files::repository("vectors/statement/{$path}"));
    }
}
