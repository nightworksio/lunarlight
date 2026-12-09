<?php

declare(strict_types=1);

namespace Lunarlight\Codegen;

/** A quote a string literal may be written in. */
enum Quote: string
{
    /** `'`. */
    case Single = 'single';
    /** `"`, which every language here has. */
    case Double = 'double';

    /** The character itself. */
    public function mark(): string
    {
        return $this === self::Single ? "'" : '"';
    }
}
