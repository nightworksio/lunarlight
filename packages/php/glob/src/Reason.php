<?php

declare(strict_types=1);

namespace Lunarlight\Glob;

/** Why a glob is refused, or why a path does not stay below its root, by the name it has in every language. */
enum Reason: string
{
    /** The glob is longer than {@see Glob::MOST_BYTES}. */
    case TooLong = 'too_long';
    /** It starts at the root of a file system rather than below one: with `/` or `\`, or with a drive such as `C:`. */
    case Absolute = 'absolute';
    /** A segment of it is `..`, which climbs out of the directory it is in. */
    case Parent = 'parent';
    /**
     * It holds a `\`, which one file system reads as a separator and another as a character of a
     * name, so where it leads depends on the machine.
     */
    case Backslash = 'backslash';
}
