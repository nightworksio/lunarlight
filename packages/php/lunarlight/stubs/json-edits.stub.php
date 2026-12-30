<?php

// The classes ext-lunarlight registers for `json`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Json\`: a value to write, the changes an edit makes to a text, and a
// text edited one edit after another. The stubs of `json` are a file for each part of it,
// `json.stub.php` and `json-<part>.stub.php`. A plain value is a `readonly` property, which the
// extension serves by a getter; what a document says may be a credential, and is read through a
// method. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Json {
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** A value to write. Nothing of it is shown. Only its factories make one. */
    final class NewValue
    {
        private function __construct()
        {
        }

        /** `null`. */
        public static function null(): self
        {
        }

        /** `true` or `false`. */
        public static function bool(bool $value): self
        {
        }

        /**
         * A number, as it is to be written, read where it is made.
         *
         * @throws JsonError of {@see Reason::Spelling} where JSON does not spell a number so
         */
        public static function number(#[SensitiveParameter] string $written): self
        {
        }

        /** A string, as it reads. */
        public static function string(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * An array of `items`, in their order.
         *
         * @param list<NewValue> $items
         * @throws TypeError where an item is not a {@see NewValue}
         */
        public static function array(#[SensitiveParameter] array $items): self
        {
        }

        /**
         * An array of the strings `texts`, in their order.
         *
         * @param list<string> $texts
         */
        public static function strings(#[SensitiveParameter] array $texts): self
        {
        }

        /**
         * An object of `members`, each `[key, value]`, in their order.
         *
         * @param list<array{string, NewValue}> $members
         * @throws TypeError where a member is not a key and a {@see NewValue}
         */
        public static function object(#[SensitiveParameter] array $members): self
        {
        }

        /** A value written as JSON already, put in as it is: an edit reads it, nothing else does. */
        public static function raw(#[SensitiveParameter] string $text): self
        {
        }

        /** It written as compact JSON, as `JSON.stringify` writes it. */
        public function compact(): string
        {
        }

        /**
         * It laid out over lines, each level indented by `indent` and each line ended by `line_end`.
         *
         * @throws JsonError of {@see Reason::TooWide} for more than {@see Layout::MOST_INDENT} spaces
         * @throws ValueError for an indent below 0 or a text other than `'tab'`
         */
        public function indented(int|string|null $indent = 2, ?LineEnd $line_end = LineEnd::Lf): string
        {
        }
    }

    /** The changes to one text, each with the bytes it replaces. */
    final class Edits
    {
        private function __construct()
        {
        }

        /**
         * The changes, in the order they are made.
         *
         * @return list<Replacement>
         */
        public function replacements(): array
        {
        }

        /** Whether there is no change. */
        public function isEmpty(): bool
        {
        }

        /**
         * `text` with the changes made.
         *
         * @throws JsonError {@see Reason::Range} where a change does not fit the text
         */
        public function apply(#[SensitiveParameter] string $text): string
        {
        }
    }

    /** One change: the bytes of `$range` replaced by `text()`. */
    final class Replacement
    {
        /**
         * The bytes it replaces.
         *
         * @var array{int, int}
         */
        public readonly array $range;

        private function __construct()
        {
        }

        /** What it puts in their place. */
        public function text(): string
        {
        }
    }

    /** A text edited one edit after another, each planned on the text as the ones before it left it. */
    final class Session
    {
        /**
         * A session on `text`, read and edited within `limits`, and with `layout` where it shows none.
         * It compacts what it holds past four times its text, unless `compaction` is false.
         *
         * @throws JsonError where `text` is not JSON within the limits
         */
        public function __construct(
            #[SensitiveParameter]
            string $text,
            ?Limits $limits = null,
            ?Layout $layout = null,
            bool $compaction = true,
        ) {
        }

        /** The text as the edits have left it. */
        public function text(): string
        {
        }

        /** The text as it was given. */
        public function original(): string
        {
        }

        /** Every change the session has made, as the bytes each replaces of the text as it was given. */
        public function edits(): Edits
        {
        }

        /**
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::set()}
         */
        public function set(array $path, #[SensitiveParameter] NewValue $value): void
        {
        }

        /**
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::put()}
         */
        public function put(array $path, #[SensitiveParameter] NewValue $value): void
        {
        }

        /**
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::insert()}
         */
        public function insert(
            array $path,
            #[SensitiveParameter]
            string $key,
            #[SensitiveParameter]
            NewValue $value,
        ): void {
        }

        /**
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::insertAt()}
         */
        public function insertAt(
            array $path,
            int $index,
            #[SensitiveParameter]
            string $key,
            #[SensitiveParameter]
            NewValue $value,
        ): void {
        }

        /**
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::remove()}
         */
        public function remove(array $path): void
        {
        }

        /**
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::rename()}
         */
        public function rename(array $path, #[SensitiveParameter] string $key): void
        {
        }
    }
}
