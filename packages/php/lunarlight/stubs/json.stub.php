<?php

// The classes ext-lunarlight registers for `json`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Json\`: a document read, its nodes and pointers, and the limits and
// layout it is read and written by. The stubs of `json` are a file for each part of it, this one
// and `json-<part>.stub.php`. A plain value is a `readonly` property, which the extension serves by
// a getter; what a document says may be a credential, and is read through a method. It is never
// loaded: the extension defines these classes. The extension's `tests/StubTest.php` holds each
// class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Json {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Units\TimeUnit;
    use RuntimeException;
    use SensitiveParameter;
    use ValueError;

    /** Why a text is not JSON, or why an edit or a canonical form cannot be made. */
    enum Reason: string
    {
        /** The text ends inside a value, or holds no value at all. */
        case End = 'end';

        /** A character stands where JSON allows none, or a byte is no part of a character of UTF-8. */
        case Unexpected = 'unexpected';

        /** A number is not written as JSON writes one. */
        case Number = 'number';

        /** A backslash in a string starts no escape. */
        case Escape = 'escape';

        /** An escape names half of a character. */
        case Surrogate = 'surrogate';

        /** A string holds a control character unescaped. */
        case Control = 'control';

        /** Something follows the value. */
        case Trailing = 'trailing';

        /** The text is longer than the limits allow, or an edit would make it so. */
        case TooLarge = 'too_large';

        /** Arrays and objects nest deeper than the limits allow, or an edit would make them. */
        case TooDeep = 'too_deep';

        /** The path names no value. */
        case NoPath = 'no_path';

        /** The path steps into a value of another kind. */
        case Mismatch = 'mismatch';

        /** The object has a member of that key already. */
        case KeyExists = 'key_exists';

        /** The object has the key more than once, so a rename would bring back the value it hides. */
        case DuplicateKey = 'duplicate_key';

        /** A new number or raw value is not spelled as JSON spells one. */
        case Spelling = 'spelling';

        /** A replacement does not fit the text. */
        case Range = 'range';

        /** An object has a key more than once where each key is asked for once. */
        case Repeated = 'repeated';

        /** A number to be written canonically is past the largest double. */
        case Overflow = 'overflow';

        /** A number to be written canonically is an integer the double it reads as writes otherwise. */
        case Inexact = 'inexact';

        /** The value of bytes read as one object is no object. */
        case NotAnObject = 'not_an_object';

        /** An indent is wider than {@see Layout::MOST_INDENT} spaces. */
        case TooWide = 'too_wide';
    }

    /** What makes a text no JSON Pointer. */
    enum PointerKind: string
    {
        /** It is longer than the limits take. */
        case TooLong = 'too_long';

        /** It has more tokens than the limits take in depth. */
        case TooDeep = 'too_deep';

        /** It is not empty and does not start with `/`. */
        case Rooted = 'rooted';

        /** A `~` is followed by neither `0` nor `1`. */
        case Escape = 'escape';
    }

    /** How a line of what is added ends, where the document has no line end of its own. */
    enum LineEnd: string
    {
        /** `\n`, as most tools write JSON. */
        case Lf = 'lf';

        /** `\r\n`. */
        case CrLf = 'crlf';
    }

    /** How a canonical form takes an integer that no double holds. */
    enum Integers: string
    {
        /** Refused as {@see Reason::Inexact} where the canonical text would name another number. */
        case Exact = 'exact';

        /** Read as the double nearest to it and written as that double, as RFC 8785 reads every number. */
        case Rounded = 'rounded';
    }

    /**
     * Why a text is not JSON, or an edit or a canonical form not made: the reason, the byte and its
     * line, and the limit passed. It never quotes the text. Only the extension makes one. Where the
     * extension carries `problem`, it explains itself as the problem its reader sees.
     */
    final class JsonError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /** Where it is, in bytes from the start of the text. */
        public readonly int $at;

        /** The line of the text {@see JsonError::$at} is on, counted from 1. */
        public readonly int $textLine;

        /** The limit passed, for a text too large or too deep, or an indent too wide. */
        public readonly ?int $limit;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): Reason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with its line as the detail.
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
     * Why a text is no JSON Pointer, and where. It never quotes the text. Only the extension makes one.
     * Where the extension carries `problem`, it explains itself as the problem its reader sees.
     */
    final class PointerError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly PointerKind $reason;

        /** The byte of the text the fault is at, the first being 0. */
        public readonly int $at;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): PointerKind
        {
        }

        /** What is wrong, in `snake_case`: the name of the kind, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with the refusal's message as the detail.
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

    /** The most a reader takes on: how many bytes, and how many arrays and objects within each other. */
    final class Limits
    {
        /** The most bytes of a text that are read, unless the limits say otherwise: 1 MiB. */
        public const int MOST_BYTES = 1_048_576;

        /** The most arrays and objects within each other, unless the limits say otherwise. */
        public const int MOST_DEPTH = 128;

        /** The reader's own limits. */
        public function __construct()
        {
        }

        /**
         * The same limits, reading a text of at most `bytes` bytes.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function bytes(int $bytes): self
        {
        }

        /**
         * The same limits, reading arrays and objects at most `depth` within each other.
         *
         * @throws ValueError where `depth` is below 0
         */
        public function depth(int $depth): self
        {
        }

        /** The most bytes of a text that are read. */
        public function mostBytes(): int
        {
        }

        /** The most arrays and objects within each other that are read. */
        public function mostDepth(): int
        {
        }
    }

    /** The layout of what is added to a document that shows none of its own. */
    final class Layout
    {
        /** The most spaces an indent is. */
        public const int MOST_INDENT = 16;

        /** What each level is indented by: a number of spaces, or `'tab'`. */
        public readonly int|string $indent;

        /** How each line ends. */
        public readonly LineEnd $lineEnd;

        /**
         * Each level indented by `indent`, a number of spaces or `'tab'`, and each line ended by
         * `lineEnd`.
         *
         * @throws JsonError of {@see Reason::TooWide} for more than {@see Layout::MOST_INDENT} spaces
         * @throws ValueError for a number below 0 or a text other than `'tab'`
         */
        public function __construct(int|string|null $indent = 2, ?LineEnd $lineEnd = LineEnd::Lf)
        {
        }
    }

    /** JSON as RFC 8259 defines it, read as the crate reads it. Its methods are static. */
    final class Json
    {
        private function __construct()
        {
        }

        /**
         * `text` read as one JSON value within `limits`, what is added to it laid out as `layout`
         * says where it shows no layout of its own.
         *
         * @throws JsonError where it is past the limits or is not JSON, a byte that is not UTF-8 among it
         */
        public static function parse(
            #[SensitiveParameter]
            string $text,
            ?Limits $limits = null,
            ?Layout $layout = null,
        ): Document {
        }

        /**
         * `text` read as {@see Json::parse()} reads it, and refused where an object has a key twice.
         *
         * @throws JsonError as {@see Json::parse()}, and {@see Reason::Repeated}
         */
        public static function parseUnique(
            #[SensitiveParameter]
            string $text,
            ?Limits $limits = null,
            ?Layout $layout = null,
        ): Document {
        }

        /**
         * `bytes` read as one JSON object, as {@see Json::parseUnique()} reads a text: what a
         * stranger sends is read for its members by name, so a value that is no object names none.
         *
         * @throws JsonError as {@see Json::parseUnique()}, and {@see Reason::NotAnObject}
         */
        public static function parseObject(
            #[SensitiveParameter]
            string $bytes,
            ?Limits $limits = null,
            ?Layout $layout = null,
        ): Document {
        }

        /**
         * `bytes` read item by item at the lists `way` leads to, the name of each member on the way or
         * `null` for every one: one item that cannot be read costs no other. What lies beside the way
         * reads as `0`, but for the members `beside` names.
         *
         * @param list<string|null> $way
         * @param list<string>|null $beside
         * @throws JsonError as {@see Json::parseUnique()}, for the text around its items
         */
        public static function itemised(
            #[SensitiveParameter]
            string $bytes,
            array $way,
            ?array $beside = null,
            ?Limits $limits = null,
        ): Itemised {
        }

        /**
         * What `text` says, as {@see Document::value()} gives it.
         *
         * @throws JsonError as {@see Json::parseUnique()}
         */
        public static function read(#[SensitiveParameter] string $text, ?Limits $limits = null): mixed
        {
        }

        /** `text` written as a JSON string, its quotes among it, as `JSON.stringify` writes one. */
        public static function quoted(#[SensitiveParameter] string $text): string
        {
        }

        /**
         * `value` as ECMAScript writes a double, as `JSON.stringify` and RFC 8785 write a number: its
         * shortest digits that read back as it, and `0` for either zero. Null for a value that is no
         * number or is infinite, which JSON writes no number for.
         */
        public static function number(float $value): ?string
        {
        }
    }

    /** A text read as JSON: each of its values, where it stands, and each key an object has twice. */
    final class Document
    {
        /**
         * Each key an earlier member of its object has, as the spans of that key and its own.
         *
         * @var list<array{array{int, int}, array{int, int}}>
         */
        public readonly array $duplicates;

        private function __construct()
        {
        }

        /** The text it was read from, which every span counts in. */
        public function text(): string
        {
        }

        /**
         * Every value, in the order it starts in the text, the document's own first.
         *
         * @return non-empty-list<Node>
         */
        public function values(): array
        {
        }

        /** The value the text is. */
        public function root(): Node
        {
        }

        /**
         * What the text says: `null`, a bool, a string, a {@see JsonNumber}, a list, or a
         * {@see JsonObject}.
         *
         * @throws JsonError {@see Reason::Repeated} where an object has a key twice
         */
        public function value(): mixed
        {
        }

        /** The value `pointer` names, where there is one. */
        public function pointed(Pointer $pointer): ?Node
        {
        }

        /**
         * The text written as RFC 8785 writes it.
         *
         * @throws JsonError {@see Reason::Repeated}, {@see Reason::Overflow} or {@see Reason::Inexact}
         */
        public function canonical(?Integers $integers = null): string
        {
        }

        /**
         * Replaces the value `path` names with `value`, written as this document writes one.
         *
         * @param list<string|int> $path
         * @throws JsonError where the path leads nowhere, the value is not spelled so, or the text would pass
         *                   the limits
         */
        public function set(array $path, #[SensitiveParameter] NewValue $value): Edits
        {
        }

        /**
         * Sets the value `path` names, adding the keys on the way that are missing.
         *
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::set()}
         */
        public function put(array $path, #[SensitiveParameter] NewValue $value): Edits
        {
        }

        /**
         * Adds a member of `key` and `value` to the object `path` names, in the object's own layout.
         *
         * @param list<string|int> $path
         * @throws JsonError where the path leads to no object, or the object has the key
         */
        public function insert(
            array $path,
            #[SensitiveParameter]
            string $key,
            #[SensitiveParameter]
            NewValue $value,
        ): Edits {
        }

        /**
         * Adds a member as {@see Document::insert()} does, at `index` among the object's members.
         *
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::insert()}, and {@see Reason::NoPath} past the last member
         * @throws ValueError where `index` is below 0
         */
        public function insertAt(
            array $path,
            int $index,
            #[SensitiveParameter]
            string $key,
            #[SensitiveParameter]
            NewValue $value,
        ): Edits {
        }

        /**
         * Takes out the member or element `path` names.
         *
         * @param list<string|int> $path
         * @throws JsonError where the path leads nowhere
         */
        public function remove(array $path): Edits
        {
        }

        /**
         * Gives the member `path` names the key `key`.
         *
         * @param list<string|int> $path
         * @throws JsonError where the path leads to no member, or the key is taken
         */
        public function rename(array $path, #[SensitiveParameter] string $key): Edits
        {
        }
    }

    /** One value of a document. What it says, its key and the path to it are read through methods. */
    final class Node
    {
        /** What it is: `null`, `bool`, `number`, `string`, `array` or `object`. */
        public readonly string $kind;

        /**
         * Its bytes, from its first to past its last.
         *
         * @var array{int, int}
         */
        public readonly array $span;

        /** Whether a later member of its object has the same key, and hides it. */
        public readonly bool $shadowed;

        private function __construct()
        {
        }

        /**
         * The path to it from the document's own value.
         *
         * @return list<string|int>
         */
        public function path(): array
        {
        }

        /** Its key, where it is the value of a member of an object. */
        public function key(): ?Key
        {
        }

        /** What its key says, and `''` for an element or the document's own value. */
        public function name(): string
        {
        }

        /** What a string says, a number as it is written, or a bool; `null` for any other value. */
        public function said(): string|bool|null
        {
        }

        /**
         * Its members' values or its elements, in order.
         *
         * @return list<Node>
         */
        public function children(): array
        {
        }

        /** What it says: `null`, a bool, a string, a {@see JsonNumber}, a list, or a {@see JsonObject}. */
        public function value(): mixed
        {
        }

        /** The pointer that names it. */
        public function pointer(): Pointer
        {
        }

        /** The nanoseconds a number counts in `unit`, as a decimal text, or `null` where it counts none. */
        public function nanoseconds(TimeUnit $unit): ?string
        {
        }

        /**
         * It written as RFC 8785 writes it.
         *
         * @throws JsonError {@see Reason::Repeated}, {@see Reason::Overflow} or {@see Reason::Inexact}
         */
        public function canonical(?Integers $integers = null): string
        {
        }
    }

    /** The key of a member. What it says is read through {@see Key::name()}. */
    final class Key
    {
        /**
         * Its bytes, its quotes among them.
         *
         * @var array{int, int}
         */
        public readonly array $span;

        private function __construct()
        {
        }

        /** What it says, its escapes read. */
        public function name(): string
        {
        }
    }

    /** A number, as it is written. */
    final class JsonNumber
    {
        /** @throws JsonError of {@see Reason::Spelling} where JSON does not spell a number so */
        public function __construct(#[SensitiveParameter] string $written)
        {
        }

        /** The number as it is written. */
        public function written(): string
        {
        }
    }

    /** An object's members, in the order they are written, each key once, with its last value. */
    final class JsonObject
    {
        private function __construct()
        {
        }

        /** The value of the member `name`, or `null` where it has none. */
        public function member(#[SensitiveParameter] string $name): mixed
        {
        }

        /** Whether it has the member `name`, `null` or not. */
        public function has(#[SensitiveParameter] string $name): bool
        {
        }

        /**
         * Each member, `[key, value]`, in the order the keys are first written.
         *
         * @return list<array{string, mixed}>
         */
        public function members(): array
        {
        }
    }

    /** A text whose lists are read item by item, made by {@see Json::itemised()}. */
    final class Itemised
    {
        private function __construct()
        {
        }

        /** The outer part, in which the item at the place `n` is written `[n]`. */
        public function outer(): Document
        {
        }

        /** How many items there are. */
        public function count(): int
        {
        }

        /**
         * The item at `place`, the first being 0, read as {@see Json::parseObject()} reads a text.
         *
         * @throws JsonError where that item cannot be read, each place counted in its own bytes
         * @throws ValueError where `place` is below 0 or past the last
         */
        public function item(int $place): Document
        {
        }
    }

    /** A JSON Pointer (RFC 6901). Its tokens are read through methods. */
    final class Pointer
    {
        private function __construct()
        {
        }

        /** The pointer to the whole document. */
        public static function root(): self
        {
        }

        /**
         * `text` read as a pointer within `limits`.
         *
         * @throws PointerError where it is too long or too deep, does not start with `/`, or holds a broken escape
         */
        public static function parse(#[SensitiveParameter] string $text, ?Limits $limits = null): self
        {
        }

        /** The pointer one token deeper. */
        public function child(#[SensitiveParameter] string $token): self
        {
        }

        /**
         * The tokens, from the outermost, as they read.
         *
         * @return list<string>
         */
        public function tokens(): array
        {
        }

        /** Whether it names the whole document. */
        public function isRoot(): bool
        {
        }

        /** The pointer as RFC 6901 writes it, each token escaped. */
        public function __toString(): string
        {
        }
    }
}
