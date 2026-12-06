<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * Text from elsewhere, written so that a terminal shows what it is: the rule a report's text writes
 * every value by, for a tool that prints names or output it did not write itself.
 *
 * A name read from somewhere else, such as a directory in a repository that was scanned, is
 * whatever its author chose. Printed as it came, a line break in it starts a line that reads as
 * the tool's own, an escape sequence moves the cursor, clears the screen or recolours what follows,
 * and a carriage return lets the rest of the name write over the start of the line. So every
 * control character is written as its escape: `\n`, `\r` and `\t` for those three, and `\u{1b}`
 * and the like for the rest.
 *
 * A character that shows as nothing can still change what is read. A right-to-left override
 * (U+202E) shows the text after it backwards, so a value can read as another than it is, and a
 * zero-width space makes two different names look the same. Each of these is written as its escape
 * too, such as `\u{202e}`. The cost is that a value which uses one honestly, an emoji joined from
 * several or a word in a script that needs a joiner, shows its parts and the escape between them.
 * Every other character, a combining mark or an emoji among them, is written as itself.
 *
 * The escapes are those of Rust's `char::escape_default`, and the Rust crate and the TypeScript
 * package write the same text the same way. A piece of the text that is not UTF-8 is written as
 * U+FFFD, as a report writes it.
 */
final class Shown
{
    /**
     * The control characters, and the characters that show as nothing and still change what a
     * reader sees: the format characters of Unicode that have no mark of their own, and the two
     * separators that end a line without being a line feed. The list is written out, and not
     * asked of a table of Unicode, so every implementation escapes exactly the same ones.
     */
    private const string ESCAPED = '/[\x{0}-\x{1f}\x{7f}-\x{9f}'
        . '\x{ad}\x{61c}\x{180e}\x{200b}-\x{200f}\x{2028}-\x{202e}\x{2060}-\x{206f}\x{feff}\x{fff9}-\x{fffb}'
        . '\x{13430}-\x{1343f}\x{1bca0}-\x{1bca3}\x{1d173}-\x{1d17a}\x{e0000}-\x{e007f}]/u';

    /**
     * One value, such as a name or a path, with every control character and every character that
     * shows as nothing written as its escape, line feed and carriage return among them.
     */
    public static function value(#[SensitiveParameter] string $value): string
    {
        return self::escaped(Utf8::lossy($value));
    }

    /**
     * Text of several lines, such as the output of a command, that keeps its lines and has every
     * other control character and every character that shows as nothing written as its escape.
     *
     * A line ends at a line feed, and a carriage return before it belongs to the ending, so text
     * written with `\r\n` comes out with `\n` alone. A carriage return that ends the text belongs to
     * the ending too, and is left out. One anywhere else would send the cursor back over what the
     * line said, and is escaped. So the line breaks of what this returns are the text's own and
     * nothing else.
     */
    public static function lines(#[SensitiveParameter] string $text): string
    {
        $lines = [];
        foreach (explode("\n", Utf8::lossy($text)) as $line) {
            $lines[] = self::escaped(str_ends_with($line, "\r") ? substr($line, 0, -1) : $line);
        }

        return implode("\n", $lines);
    }

    /** `text`, which is UTF-8, with every character of {@see Shown::ESCAPED} as its escape. */
    private static function escaped(#[SensitiveParameter] string $text): string
    {
        return Pcre::replacedBy(self::ESCAPED, self::escape(...), $text);
    }

    /** @param array<int|string, string> $character */
    private static function escape(#[SensitiveParameter] array $character): string
    {
        return match ($character[0]) {
            "\t" => '\t',
            "\n" => '\n',
            "\r" => '\r',
            default => \sprintf('\u{%x}', Utf8::ord($character[0])),
        };
    }
}
