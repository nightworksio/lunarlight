<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

use InvalidArgumentException;
use Lunarlight\Bytes\Text;

/**
 * A code that explains nothing, which cannot be declared.
 *
 * A code is letters, digits, `-` and `_`, its status is an error's, from 400 to 599, its
 * exit code is from 1 to 125, and its title and docs are not blank. The code is quoted as the
 * Rust crate quotes it, so the message is the crate's in every language.
 */
final class Unexplained extends InvalidArgumentException
{
    /** @internal */
    public function __construct(string $code)
    {
        parent::__construct(Text::debugQuoted($code) . ' explains nothing; a code is letters, digits, - and _,'
            . ' its status is from 400 to 599, its exit code from 1 to 125, and its title and docs are not blank');
    }
}
