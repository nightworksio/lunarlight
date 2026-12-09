<?php

declare(strict_types=1);

namespace Lunarlight\Json;

/** What makes a text no JSON Pointer, by its name in every language. */
enum PointerKind: string
{
    /** It is longer than the limits take. */
    case TooLong = 'too_long';
    /** It has more tokens than the limits take in depth. */
    case TooDeep = 'too_deep';
    /** It is not empty and does not start with `/`. */
    case Rooted = 'rooted';
    /** A `~` is followed by neither `0` nor `1`. */
    case Escape = 'escape';

    /** What is wrong, as a sentence without its full stop. */
    public function says(): string
    {
        return match ($this) {
            self::TooLong => 'the pointer is longer than is read',
            self::TooDeep => 'the pointer is deeper than is read',
            self::Rooted => 'a pointer is empty or starts with `/`',
            self::Escape => 'a `~` in a pointer is written `~0`, and a `/` in a token `~1`',
        };
    }
}
