<?php

declare(strict_types=1);

namespace Lunarlight\Csv;

/** The encoding a file was read in, by the name WHATWG's encoding standard gives it. */
enum Encoding: string
{
    case Utf8 = 'utf-8';
    /** UTF-16 with the low byte of each code unit first. */
    case Utf16Le = 'utf-16le';
    /** UTF-16 with the high byte of each code unit first. */
    case Utf16Be = 'utf-16be';
    /** Windows-1252, a byte to a character, as WHATWG's encoding standard reads it. */
    case Windows1252 = 'windows-1252';
}
