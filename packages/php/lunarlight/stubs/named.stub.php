<?php

// The classes ext-lunarlight registers for `named`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Named\`. It is never loaded: the extension defines these classes.
// The extension's `tests/StubTest.php` holds each class, property and method here to the
// extension's own.

declare(strict_types=1);

namespace Lunarlight\Named {
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * How many edits a misspelt name may be from a known one and still be taken for it: one edit
     * for every `lettersPerEdit` characters of the misspelt name, and never fewer than `fewest`, or,
     * as {@see Budget::adding()} makes one, that share and `fewest` together.
     *
     * A short name has few letters to go wrong, so a share of its length alone would allow it none,
     * and `fewest` lets a two-letter name still find its one-letter slip. A long name has room for
     * more slips, and a share of its length lets it have them.
     */
    final class Budget
    {
        /** The fewest edits {@see Budget::standard()} allows any name. */
        public const int FEWEST = 1;

        /** How many characters of a name each further edit of {@see Budget::standard()} takes. */
        public const int LETTERS_PER_EDIT = 3;

        /**
         * One edit, or one for every three characters of a longer name: a slip in a short name, and
         * a few in a long one, but not a name that shares only some of its letters.
         */
        public static function standard(): self
        {
        }

        /**
         * A budget of `fewest` edits, or one for every `letters` characters of the misspelt name
         * where that is more. A `letters` of 0 allows no share of the length, and `fewest` edits
         * alone.
         *
         * @throws ValueError where either is below zero
         */
        public static function of(int $fewest, int $letters): self
        {
        }

        /**
         * A budget of `fewest` edits, and one more for every `letters` characters of the misspelt
         * name. It grows from the first characters on, where {@see Budget::of()} allows `fewest`
         * alone until the share of the length passes it. A `letters` of 0 adds nothing.
         *
         * @throws ValueError where either is below zero
         */
        public static function adding(int $fewest, int $letters): self
        {
        }

        /** The fewest edits it allows any name. */
        public function fewest(): int
        {
        }

        /** How many characters of a name each further edit takes, or 0 where the length allows none. */
        public function lettersPerEdit(): int
        {
        }

        /**
         * Whether the share of the length is added to the fewest, as {@see Budget::adding()} makes
         * one, or allowed in its place where it is more.
         */
        public function adds(): bool
        {
        }

        /** How many edits it allows `name`, counted from its characters, as UTF-8 reads them. */
        public function allows(#[SensitiveParameter] string $name): int
        {
        }
    }

    /**
     * The known name a misspelt one most likely meant: `newcode` is `newCode`, `tress` is `trees`.
     *
     * Every count here is of characters, Unicode scalar values, and never of bytes. A text is read
     * as UTF-8, with each piece that is none as U+FFFD.
     */
    final class Nearest
    {
        /**
         * The name of `known` that `name` most likely meant: the one fewest edits from it, within
         * what `budget` allows `name` ({@see Budget::standard()} where none is given), or null where
         * no name is that near.
         *
         * Letters are compared without their case, ASCII's alone. Where two names are equally near,
         * one that `name` is the start of wins; of names still equal, the first in `known`. The
         * name is answered as `known` writes it.
         *
         * @param iterable<string> $known
         *
         * @throws TypeError where `known` is no iterable or a known name is not a string
         */
        public static function to(
            #[SensitiveParameter]
            string $name,
            #[SensitiveParameter]
            iterable $known,
            ?Budget $budget = null,
        ): ?string {
        }

        /**
         * How many characters must be inserted, removed or replaced to make `one` into `other`:
         * their Levenshtein distance, in characters. Case counts: `a` and `A` are one edit apart.
         */
        public static function edits(#[SensitiveParameter] string $one, #[SensitiveParameter] string $other): int
        {
        }

        /**
         * The edits between `one` and `other` as {@see Nearest::edits()} counts them, where they are
         * at most `most`, or null where they are more. Only the cells of the table near its diagonal
         * are counted, so the work grows with `most` and not with the square of the length.
         *
         * @throws ValueError where `most` is below zero
         */
        public static function within(
            #[SensitiveParameter]
            string $one,
            #[SensitiveParameter]
            string $other,
            int $most,
        ): ?int {
        }
    }

    /**
     * How the words of a name are joined, by the name every language gives the casing. Each joins
     * the words {@see Casing::words()} finds, so a name in any case is written in any other the same
     * way in every language. Upper and lower case are those of ASCII, which is all a word holds.
     */
    enum Casing: string
    {
        /** `user_id`: lower case, joined by `_`. */
        case Snake = 'snake';

        /** `USER_ID`: upper case, joined by `_`. */
        case ScreamingSnake = 'screaming_snake';

        /** `user-id`: lower case, joined by `-`, for files, packages and addresses rather than names. */
        case Kebab = 'kebab';

        /** `userId`: the first word in lower case, each after it with its first letter in upper case. */
        case Camel = 'camel';

        /**
         * `UserId`: each word with its first letter in upper case and the rest in lower case, an
         * acronym among them (`HttpServer`).
         */
        case Pascal = 'pascal';

        /**
         * `text` in this casing: its words, joined. In camel and Pascal case a word that starts with a
         * digit runs into the one before it, and `_` stands between a word that ends in a digit and
         * one that starts with one, so that `v1.2` is `v1_2`.
         */
        public function of(#[SensitiveParameter] string $text): string
        {
        }

        /**
         * The words of `text`, each as it is written there: runs of ASCII letters and digits, split
         * where an upper-case letter follows a lower-case one (`userId`) or starts a word after an
         * acronym (`HTTPServer`), a digit carrying on its word (`HTTP2`, `2fa`). Every other
         * character parts two words and belongs to neither, beyond ASCII among them.
         *
         * @return list<string>
         */
        public static function words(#[SensitiveParameter] string $text): array
        {
        }
    }
}
