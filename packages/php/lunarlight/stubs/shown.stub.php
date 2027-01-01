<?php

// The class ext-lunarlight registers for `shown`, as PHP declares it, for an analysis and for an
// editor, under `Lunarlight\Shown\`. It is never loaded: the extension defines this class. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Shown {
    use SensitiveParameter;
    use ValueError;

    /**
     * Text from elsewhere, written so that a terminal or a log shows what it is.
     *
     * Every control character is written as its escape: `\n`, `\r` and `\t` for those three, and
     * `\u{1b}` and the like for the rest. A character that shows as nothing, a format character of
     * Unicode ({@see Shown::FORMAT}), a line or paragraph separator or a blank that is no format
     * character ({@see Shown::BLANK}), is written as its escape too, such as `\u{202e}`. A
     * backslash is written as two, so that no text reads as an escape. Every other character is
     * written as itself. The escapes are those of Rust's `char::escape_default`. A piece of the
     * text that is not UTF-8 is written as U+FFFD by `value` and `lines`, and as the escape of each
     * of its bytes by the others.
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
         * The characters that show as nothing and are no format characters of Unicode, such as the
         * variation selectors but U+FE0F and the Hangul fillers, as the body of a PCRE character
         * class. With `FORMAT` and `LINE_SEPARATORS` they are every character `value` escapes
         * besides the control characters and the backslash.
         */
        public const string BLANK = '\x{34f}\x{115f}-\x{1160}\x{180b}-\x{180d}\x{180f}\x{3164}'
            . '\x{fe00}-\x{fe0e}\x{ffa0}\x{e0100}-\x{e01ef}';

        /**
         * One value, such as a name or a path, with every control character and every character
         * that shows as nothing written as its escape, line feed and carriage return among them, and
         * a backslash as two, so that no text reads as an escape.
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
         * Bytes that should be text and need not be, such as a file's name, written as `value`
         * writes a text, each byte that is no text as `\x` and its two hexadecimal digits. So two
         * names that differ in a byte are shown as two.
         */
        public static function bytes(#[SensitiveParameter] string $bytes): string
        {
        }

        /**
         * How many columns of a terminal `text` takes, on one line: two for an ideograph or an
         * emoji, none for a mark over another character, and one for any other. Where terminals
         * differ, as on a family of emoji joined into one, the larger is counted.
         */
        public static function columns(#[SensitiveParameter] string $text): int
        {
        }

        /**
         * One value, written as `bytes` writes it and held to `columns` of a terminal: as it is
         * where it fits, and otherwise cut, with `mark` after what is kept, `…` where it is null,
         * counted in `columns`. Where `middle` is true, its start and its end are kept, with the mark
         * between them. The cut is never within a character a reader sees as one or within an escape.
         *
         * @throws ValueError where `columns` is below zero
         */
        public static function within(
            #[SensitiveParameter]
            string $value,
            int $columns,
            bool $middle = false,
            ?string $mark = null,
        ): string {
        }

        /**
         * Text of several lines, such as the output of a command, as lines of at most `columns` of
         * a terminal, two at the least, each written as `bytes` writes a value. A line is broken at
         * the last space that leaves it within them, and a word wider than a line within it. A line
         * that goes on is not told from a line of the text: a caller that has to, indents each.
         * Where `whole` is true, a word wider than a line is left whole on a line of its own.
         *
         * @return list<string>
         *
         * @throws ValueError where `columns` is below zero
         */
        public static function wrapped(
            #[SensitiveParameter]
            string $text,
            int $columns,
            bool $whole = false,
        ): array {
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
         * its own: a format character, a line or paragraph separator, or a blank that is no format
         * character ({@see Shown::BLANK}).
         */
        public static function isInvisible(#[SensitiveParameter] string $character): bool
        {
        }

        /**
         * Whether Unicode lets a reader pass over `character`, one character in UTF-8, as if it were
         * not there, by its property `Default_Ignorable_Code_Point`: for a caller that refuses a
         * name in which two readers could see two different texts. Nothing here escapes by it: it
         * holds every variation selector, U+FE0F in an ordinary emoji among them.
         */
        public static function isDefaultIgnorable(#[SensitiveParameter] string $character): bool
        {
        }
    }
}
