<?php

declare(strict_types=1);

namespace Lunarlight\Config;

/** Why a file is not read or not changed, by the name it has in every language. */
enum Reason: string
{
    /** The file is longer than its limit. */
    case TooLarge = 'too_large';
    /** The file has more lines than its limit. */
    case TooManyLines = 'too_many_lines';
    /** What is written into one line holds a line end. */
    case LineBreak = 'line_break';
    /** The format cannot write the key or the section. */
    case Key = 'key';
    /** The format cannot name the path. */
    case Path = 'path';
    /** The marks could be read as each other or as nothing. */
    case Marks = 'marks';
    /** A region's body holds a line that starts as one of its marks. */
    case Body = 'body';
    /** An INI file, or what was to be written into one, is not UTF-8, as no Rust string can be. */
    case NotUtf8 = 'not_utf8';
    /** A list within a list, which Qt writes only as its binary stream, was to be written. */
    case Nested = 'nested';
    /** A setting opens a quote nothing closes, which the value written would close. */
    case Unclosed = 'unclosed';
    /** The YAML is refused, for the reason the yaml package names, which is the error's kind. */
    case Yaml = 'yaml';

    /** What it means, as the end of a sentence, with the limit it went past where it has one. */
    public function says(?int $limit): string
    {
        return match ($this) {
            self::TooLarge => "the file is longer than {$limit} bytes",
            self::TooManyLines => "the file has more than {$limit} lines",
            self::LineBreak => 'what is written into one line holds a line end',
            self::Key => 'the format cannot write the key or the section',
            self::Path => 'the format cannot name the path',
            self::Marks => 'the marks could be read as each other or as nothing',
            self::Body => "the region's body holds a line that starts as a mark",
            self::Unclosed => 'a quote nothing closes would take the value written',
            self::NotUtf8 => 'the text is not UTF-8',
            self::Nested => 'a list within a list has no place in an INI file',
            self::Yaml => 'the YAML is refused',
        };
    }
}
