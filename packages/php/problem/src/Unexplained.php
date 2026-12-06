<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

use InvalidArgumentException;

/**
 * A code that explains nothing, which cannot be declared.
 *
 * A code is letters, digits, `-` and `_`, its status is an error's, from 400 to 599, its
 * exit code is from 1 to 125, and its title and docs are not blank.
 */
final class Unexplained extends InvalidArgumentException
{
    /** @internal */
    public function __construct(string $code)
    {
        $quoted = json_encode($code, JSON_INVALID_UTF8_SUBSTITUTE | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR);
        parent::__construct($quoted . ' explains nothing: a code is letters, digits, - and _,'
            . ' its status is from 400 to 599, its exit code from 1 to 125, and its title and docs are not blank');
    }
}
