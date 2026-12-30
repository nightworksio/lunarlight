<?php

// The classes ext-lunarlight registers for `merge`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Merge\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Merge {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** One of the two sides of a merge, its value the name it has in every language. */
    enum Side: string
    {
        /** The side a merge is made for. */
        case Ours = 'ours';

        /** The side that is merged in. */
        case Theirs = 'theirs';
    }

    /** One of the three texts of a merge, its value the name it has in every language. */
    enum Version: string
    {
        /** What both sides started from. */
        case Base = 'base';

        /** The side a merge is made for. */
        case Ours = 'ours';

        /** The side that is merged in. */
        case Theirs = 'theirs';
    }

    /** How two sides disagree about a key, its value the name the kind has in every language. */
    enum Kind: string
    {
        /** The base holds the key, and each side changed it to another value. */
        case BothEdited = 'both_edited';

        /** The base holds the key, one side changed its value and the other removed it. */
        case EditedAndDeleted = 'edited_and_deleted';

        /** The base does not hold the key, and each side added it with another value. */
        case BothAdded = 'both_added';
    }

    /** Why three texts were not merged, by the name each has in every language. */
    enum Reason: string
    {
        /** A text has more lines than are merged. */
        case TooManyLines = 'too_many_lines';

        /** A side differs from the base by more lines than are merged. */
        case TooManyEdits = 'too_many_edits';
    }

    /**
     * Why three texts were not merged: the reason, the text it is about, and the limit passed. It
     * holds nothing of a text. Only the extension makes one. Where the extension carries `problem`,
     * it explains itself as the problem its reader sees.
     */
    final class MergeError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /** The text it is about: the one with too many lines, or the side that differs by too many. */
        public readonly Version $version;

        /** The limit passed, in lines. */
        public readonly int $most;

        private function __construct()
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with the refusal's message as its detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * How much a merge of texts takes on: the lines of one text, and the lines by which a side
     * differs from the base. Past one, the texts are refused, and nothing coarser is tried in their
     * place.
     */
    final class Limits
    {
        /** The merge's own limits, which a file a person wrote fits. */
        public function __construct()
        {
        }

        /**
         * The same limits, merging texts of at most `lines` lines each.
         *
         * @throws ValueError where it is below 0
         */
        public function lines(int $lines): self
        {
        }

        /**
         * The same limits, merging a side that differs from the base by at most `edits` lines: those
         * of the base it leaves out and those it puts in, counted together.
         *
         * @throws ValueError where it is below 0
         */
        public function edits(int $edits): self
        {
        }

        /** The most lines of one text. */
        public function mostLines(): int
        {
        }

        /** The most lines a side may differ from the base by. */
        public function mostEdits(): int
        {
        }
    }

    /**
     * A key both sides changed, to values that are not the same, with what each of the three maps
     * holds for it. The key and the values are behind methods. Only the extension makes one.
     */
    final class Conflict
    {
        /** How the sides disagree. */
        public readonly Kind $kind;

        /** The side that removed the key, for EditedAndDeleted alone: that side holds nothing for it. */
        public readonly ?Side $deleted;

        /** The key, as the string PHP writes it as. */
        public function key(): string
        {
        }

        /**
         * What the base holds for the key: its value, or its digest where the base holds digests.
         * Null for BothAdded, where it holds nothing.
         */
        public function base(): mixed
        {
        }

        /** What ours holds for the key, and null where ours removed it. */
        public function ours(): mixed
        {
        }

        /** What theirs holds for the key, and null where theirs removed it. */
        public function theirs(): mixed
        {
        }
    }

    /**
     * Two maps merged: every key the sides agree on, and every key they do not. What it holds is
     * behind {@see Merged::merged()} and {@see Merged::conflicts()}. Only the extension makes one.
     */
    final class Merged
    {
        /** Whether the sides agree on every key. */
        public readonly bool $clean;

        /**
         * Every key that is settled, with its value, in the order of the keys' bytes. A key in
         * {@see Merged::conflicts()} is not here: no side's value is taken for it until somebody
         * chooses.
         *
         * @return array<array-key, mixed>
         */
        public function merged(): array
        {
        }

        /**
         * Every key the sides disagree on, in the order of the keys' bytes.
         *
         * @return list<Conflict>
         */
        public function conflicts(): array
        {
        }
    }

    /**
     * Merges two maps by their keys, over the map both started from. A map is an array, and a value
     * is null, a boolean, a number, a string or an array of them: two arrays are the same value
     * where they are lists of the same values in the same order, or hold the same keys with the same
     * values in any order.
     */
    final class Keyed
    {
        /**
         * `ours` and `theirs` merged over `base`: a key one side changed is as that side holds it,
         * and a key both changed to values that are not the same is a conflict.
         *
         * @param array<array-key, mixed> $base
         * @param array<array-key, mixed> $ours
         * @param array<array-key, mixed> $theirs
         * @throws TypeError where a value is none
         * @throws ValueError where a value is within more arrays than are read
         */
        public static function merge(
            #[SensitiveParameter]
            array $base,
            #[SensitiveParameter]
            array $ours,
            #[SensitiveParameter]
            array $theirs,
        ): Merged {
        }

        /**
         * `ours` and `theirs` merged over a base that holds no values: `base` holds the digest of
         * each value as it was, `mine` the digest of each value ours holds and `yours` of each
         * theirs holds, by the same keys and made the same way. A side changed a key where its
         * digest is not the base's, and two values are the same where their digests are. A conflict
         * answers the base's digest for its base.
         *
         * @param array<array-key, string> $base
         * @param array<array-key, mixed> $ours
         * @param array<array-key, mixed> $theirs
         * @param array<array-key, string> $mine
         * @param array<array-key, string> $yours
         * @throws TypeError where a value is none or a digest is no string
         * @throws ValueError where a side's digests are not of the keys it holds, or a value is
         *                    within more arrays than are read
         */
        public static function digested(
            #[SensitiveParameter]
            array $base,
            #[SensitiveParameter]
            array $ours,
            #[SensitiveParameter]
            array $theirs,
            #[SensitiveParameter]
            array $mine,
            #[SensitiveParameter]
            array $yours,
        ): Merged {
        }
    }

    /**
     * A part of a merged text, its lines as they were written, line ends and all: settled, or a
     * conflict as the base, ours and theirs each have it. Only the extension makes one.
     */
    final class Hunk
    {
        /** Whether it is settled. */
        public readonly bool $clean;

        /** Its lines where it is settled, and null where it is a conflict. */
        public function text(): ?string
        {
        }

        /** The base's lines of a conflict, and null where it is settled. */
        public function base(): ?string
        {
        }

        /** Ours' lines of a conflict, and null where it is settled. */
        public function ours(): ?string
        {
        }

        /** Theirs' lines of a conflict, and null where it is settled. */
        public function theirs(): ?string
        {
        }
    }

    /**
     * Three texts merged: the parts that are settled, and the parts the sides disagree on. Its parts
     * are behind {@see TextMerge::hunks()}. Only the extension makes one.
     */
    final class TextMerge
    {
        /** What opens a conflict, before ours' lines. */
        public const string MARKER_OURS = '<<<<<<<';

        /** What opens the base's lines of a conflict, where they are written. */
        public const string MARKER_BASE = '|||||||';

        /** What parts ours' lines of a conflict, or the base's, from theirs'. */
        public const string MARKER_THEIRS = '=======';

        /** What closes a conflict, after theirs' lines. */
        public const string MARKER_END = '>>>>>>>';

        /** Whether every part is settled, so that the parts are the merged text. */
        public readonly bool $clean;

        /**
         * `ours` and `theirs` merged over `base`, the text both started from, line by line, within
         * `limits` or the merge's own.
         *
         * @throws MergeError where a text has more lines, or a side differs from the base by more
         *                    lines, than the limits take
         */
        public static function of(
            #[SensitiveParameter]
            string $base,
            #[SensitiveParameter]
            string $ours,
            #[SensitiveParameter]
            string $theirs,
            ?Limits $limits = null,
        ): self {
        }

        /**
         * Its parts, in the order of the text.
         *
         * @return list<Hunk>
         */
        public function hunks(): array
        {
        }

        /** The merged text, or null where a part of it is a conflict. */
        public function text(): ?string
        {
        }

        /**
         * The merged text with each conflict written between markers, as `git` writes one, labelled
         * `ours` and `theirs`. A label is one line, and an empty one is a marker alone.
         */
        public function written(string $ours, string $theirs): string
        {
        }

        /** The same, with the base's lines of each conflict written between, labelled `base`. */
        public function writtenWithBase(string $ours, string $base, string $theirs): string
        {
        }
    }
}
