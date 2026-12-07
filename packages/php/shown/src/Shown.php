<?php

declare(strict_types=1);

namespace Lunarlight\Shown;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * Text from elsewhere, written so that a terminal or a log shows what it is.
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
 * too, such as `\u{202e}`: the format characters of Unicode ({@see Shown::FORMAT}) and the line
 * and paragraph separators. The cost is that a value which uses one honestly, an emoji joined from
 * several or a word in a script that needs a joiner, shows its parts and the escape between them.
 * Every other character, a combining mark or an emoji among them, is written as itself.
 *
 * The escapes are those of Rust's `char::escape_default`, and the Rust crate `lunarlight-shown`
 * and the TypeScript package write the same text the same way. A piece of the text that is not
 * UTF-8 is written as U+FFFD. A refusal that quotes what it refuses uses
 * `Lunarlight\Bytes\Text::debugQuoted` instead, which is Rust's `{:?}`, quoted, by other rules.
 */
final class Shown
{
    /**
     * The format characters of Unicode 16 (general category Cf), which show as nothing or shape
     * the characters around them, as the body of a PCRE character class: the soft hyphen, the
     * Arabic number signs and the marks that span the digits after them, the Arabic letter mark,
     * the Mongolian vowel separator, the zero-width spaces and joiners, the marks, embeddings,
     * overrides and isolates of direction, the word joiner and the invisible operators, the byte
     * order mark, the interlinear annotation marks, the Kaithi number signs, the format controls
     * of Egyptian hieroglyphs, of shorthand and of musical notation, and the tag characters.
     *
     * The list is written out, and not asked of a table of Unicode, so that every implementation
     * counts exactly the same ones; the Rust crate holds the same list, and a test holds this one
     * to it. A log that drops what would make a line read otherwise than it is drops these.
     */
    public const string FORMAT = '\x{ad}\x{600}-\x{605}\x{61c}\x{6dd}\x{70f}\x{890}-\x{891}\x{8e2}'
        . '\x{180e}\x{200b}-\x{200f}\x{202a}-\x{202e}\x{2060}-\x{206f}\x{feff}\x{fff9}-\x{fffb}'
        . '\x{110bd}\x{110cd}\x{13430}-\x{1343f}\x{1bca0}-\x{1bca3}\x{1d173}-\x{1d17a}\x{e0000}-\x{e007f}';

    /**
     * The line and paragraph separators, which end a line without being a line feed, as the body
     * of a PCRE character class: an editor or a browser breaks the line there, and a terminal
     * shows nothing.
     */
    public const string LINE_SEPARATORS = '\x{2028}\x{2029}';

    /** Every character that is written as its escape: the control characters, and the invisible ones. */
    private const string ESCAPED = '/[\x{0}-\x{1f}\x{7f}-\x{9f}' . self::FORMAT . self::LINE_SEPARATORS . ']/u';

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

    /**
     * Whether `character`, one character in UTF-8, is a format character of Unicode
     * ({@see Shown::FORMAT}): one that shows as nothing, or that shapes the characters after it.
     */
    public static function isFormat(#[SensitiveParameter] string $character): bool
    {
        return preg_match('/^[' . self::FORMAT . ']$/Du', $character) === 1;
    }

    /**
     * Whether `character`, one character in UTF-8, changes what a reader sees without a mark of
     * its own: a format character, or a line or paragraph separator. These are what
     * {@see Shown::value()} writes as their escapes, besides the control characters.
     */
    public static function isInvisible(#[SensitiveParameter] string $character): bool
    {
        return preg_match('/^[' . self::FORMAT . self::LINE_SEPARATORS . ']$/Du', $character) === 1;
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
