<?php

// The class ext-lunarlight registers for `shown`, as PHP declares it, for an analysis and for an
// editor, under `Lunarlight\Shown\`. It is never loaded: the extension defines this class. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Shown {
    use SensitiveParameter;

    /**
     * Text from elsewhere, written so that a terminal or a log shows what it is.
     *
     * Every control character is written as its escape: `\n`, `\r` and `\t` for those three, and
     * `\u{1b}` and the like for the rest. A character that shows as nothing, a format character of
     * Unicode ({@see Shown::FORMAT}) or a line or paragraph separator, is written as its escape
     * too, such as `\u{202e}`. Every other character is written as itself. The escapes are those of
     * Rust's `char::escape_default`. A piece of the text that is not UTF-8 is written as U+FFFD.
     */
    final class Shown
    {
        /**
         * The format characters of Unicode 16 (general category Cf), which show as nothing or shape
         * the characters around them, as the body of a PCRE character class. The crate holds the
         * same list, and a test holds this one to it.
         */
        public const string FORMAT = '\x{ad}\x{600}-\x{605}\x{61c}\x{6dd}\x{70f}\x{890}-\x{891}\x{8e2}'
            . '\x{180e}\x{200b}-\x{200f}\x{202a}-\x{202e}\x{2060}-\x{206f}\x{feff}\x{fff9}-\x{fffb}'
            . '\x{110bd}\x{110cd}\x{13430}-\x{1343f}\x{1bca0}-\x{1bca3}\x{1d173}-\x{1d17a}\x{e0000}-\x{e007f}';

        /**
         * The line and paragraph separators, which end a line without being a line feed, as the body
         * of a PCRE character class.
         */
        public const string LINE_SEPARATORS = '\x{2028}\x{2029}';

        /**
         * One value, such as a name or a path, with every control character and every character
         * that shows as nothing written as its escape, line feed and carriage return among them.
         */
        public static function value(#[SensitiveParameter] string $value): string
        {
        }

        /**
         * Text of several lines, such as the output of a command, that keeps its lines and has
         * every other control character and every character that shows as nothing written as its
         * escape. A carriage return before a line feed, or at the end of the text, belongs to the
         * line's ending; one anywhere else is escaped.
         */
        public static function lines(#[SensitiveParameter] string $text): string
        {
        }

        /**
         * Whether `character`, one character in UTF-8, is a format character of Unicode
         * ({@see Shown::FORMAT}): one that shows as nothing, or that shapes the characters after it.
         */
        public static function isFormat(#[SensitiveParameter] string $character): bool
        {
        }

        /**
         * Whether `character`, one character in UTF-8, changes what a reader sees without a mark of
         * its own: a format character, or a line or paragraph separator.
         */
        public static function isInvisible(#[SensitiveParameter] string $character): bool
        {
        }
    }
}
