<?php

// The class ext-lunarlight registers for `prose`, as PHP declares it, for an analysis and for an
// editor, under `Lunarlight\Prose\`. It is never loaded: the extension defines this class. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Prose {
    use SensitiveParameter;

    /**
     * Whether a text is prose or a token.
     *
     * A tool that reads the texts of a program meets those written for a person, a label or a
     * sentence, and those written for a machine: a URL, a path, the name of a key, a list of class
     * names, a date pattern. The kinds are asked in one order and the first that fits is the answer.
     * Only the first {@see Prose::MOST_READ} bytes of a text are read, and a piece of it that is not
     * UTF-8 is read as U+FFFD.
     */
    final class Prose
    {
        /** How many bytes of a text are read: 16 KiB. */
        public const int MOST_READ = 16_384;

        /** The fewest letters of prose, where a caller sets none. */
        public const int LEAST_LETTERS = 2;

        /** The fewest words of prose, where a caller sets none. */
        public const int LEAST_WORDS = 1;

        /** The least share of the characters of prose that are letters, where a caller sets none. */
        public const float LEAST_LETTER_SHARE = 0.5;

        /**
         * The name of what `text` is: `blank`, `url`, `email`, `mime`, `path`, `number`, `color`,
         * `pattern`, `regex`, `css_classes`, `identifier` or `symbol`, the first of them it fits in
         * that order, or `prose` where it fits none and meets the thresholds, or `other`.
         *
         * A threshold left out is the class's constant. A text is prose where it has
         * `leastLetters` letters, of any script, `leastWords` words that hold a letter, and
         * `leastLetterShare` of its characters, from 0 to 1 and white space left out, are
         * letters. A count below zero asks for none, as zero does.
         */
        public static function kind(
            #[SensitiveParameter]
            string $text,
            ?int $leastLetters = null,
            ?int $leastWords = null,
            ?float $leastLetterShare = null,
        ): string {
        }

        /**
         * The style `text` is written in where it is an identifier: `snake`, `screaming`, `kebab`,
         * `camel`, `pascal` or `dotted`.
         */
        public static function style(#[SensitiveParameter] string $text): ?string
        {
        }

        /** What `text` writes where it is a pattern: `date` or `printf`. */
        public static function pattern(#[SensitiveParameter] string $text): ?string
        {
        }
    }
}
