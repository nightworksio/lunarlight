<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

/** Why a whole file is refused, or a path's owners not looked for, by the name it has in every language. */
enum Kind: string
{
    /** The file is longer than its limits allow. GitHub reads no file of more than 3 MiB. */
    case TooLong = 'too_long';
    /** The file has more lines than its limits allow. */
    case TooManyLines = 'too_many_lines';
    /** A Forgejo file's expressions compile to more than its limits allow together. */
    case Compiled = 'compiled';
    /** The path is longer than its limits allow. */
    case PathTooLong = 'path_too_long';
}
