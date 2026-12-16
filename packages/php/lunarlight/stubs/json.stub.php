<?php

// The classes ext-lunarlight registers for `json`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Json\`. A plain value is a `readonly` property, which the extension
// serves by a getter; what a document says may be a credential, and is read through a method. It is
// never loaded: the extension defines these classes. The extension's `tests/StubTest.php` holds each
// class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Json {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Units\TimeUnit;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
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

    /** The version of JSON-RPC an envelope is written in. */
    enum RpcVersion: string
    {
        /** 1.0: no `jsonrpc` member, an `id` on every call, and a `result` and an `error` on every answer. */
        case One = '1.0';

        /** 2.0: `"jsonrpc": "2.0"` on every envelope. */
        case Two = '2.0';
    }

    /** What makes an envelope no JSON-RPC one. */
    enum RpcFlaw: string
    {
        /** It is not an object. */
        case NotAnObject = 'not_an_object';

        /** It has a key twice. */
        case Repeated = 'repeated';

        /** Its `jsonrpc` is not `"2.0"`. */
        case Version = 'version';

        /** A request's `method` is not a string, or it has none. */
        case Method = 'method';

        /** A request's `params` is not an array or, in 2.0, an object, or a request of 1.0 has none. */
        case Params = 'params';

        /** Its `id` is not a string, a number or `null`, or one it must have is missing. */
        case Id = 'id';

        /** An answer has both a result and an error, or neither. */
        case Outcome = 'outcome';

        /** An answer of 2.0 has an `error` that is not an object with an integer code and a string message. */
        case Error = 'error';

        /** A batch is an empty array. */
        case Empty = 'empty';
    }

    /**
     * Why a text is not JSON, or an edit or a canonical form not made: the reason, the byte and its
     * line, and the limit passed. It never quotes the text. Only the extension makes one. Where the
     * extension carries `problem`, it explains itself as the problem its reader sees.
     */
    final class JsonError extends RuntimeException implements Explain
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /** Where it is, in bytes from the start of the text. */
        public readonly int $at;

        /** The line of the text {@see JsonError::$at} is on, counted from 1. */
        public readonly int $textLine;

        /** The limit passed, for a text too large or too deep. */
        public readonly ?int $limit;

        private function __construct() {}

        /** What is wrong. */
        public function reason(): Reason {}

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string {}

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with its line as the detail.
         */
        public function explain(Code $code): Problem {}
    }

    /**
     * Why a text is no JSON Pointer, and where. It never quotes the text. Only the extension makes one.
     * Where the extension carries `problem`, it explains itself as the problem its reader sees.
     */
    final class PointerError extends RuntimeException implements Explain
    {
        /** What is wrong. */
        public readonly PointerKind $reason;

        /** The byte of the text the fault is at, the first being 0. */
        public readonly int $at;

        private function __construct() {}

        /** What is wrong. */
        public function reason(): PointerKind {}

        /** What is wrong, in `snake_case`: the name of the kind, the same in every language. */
        public function kind(): string {}

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with the refusal's message as the detail.
         */
        public function explain(Code $code): Problem {}
    }

    /** The most a reader takes on: how many bytes, and how many arrays and objects within each other. */
    final class Limits
    {
        /** The most bytes of a text that are read, unless the limits say otherwise: 1 MiB. */
        public const int MOST_BYTES = 1_048_576;

        /** The most arrays and objects within each other, unless the limits say otherwise. */
        public const int MOST_DEPTH = 128;

        /** The reader's own limits. */
        public function __construct() {}

        /**
         * The same limits, reading a text of at most `bytes` bytes.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function bytes(int $bytes): self {}

        /**
         * The same limits, reading arrays and objects at most `depth` within each other.
         *
         * @throws ValueError where `depth` is below 0
         */
        public function depth(int $depth): self {}

        /** The most bytes of a text that are read. */
        public function mostBytes(): int {}

        /** The most arrays and objects within each other that are read. */
        public function mostDepth(): int {}
    }

    /** The layout of what is added to a document that shows none of its own. */
    final class Layout
    {
        /** What each level is indented by: a number of spaces, or `'tab'`. */
        public readonly int|string $indent;

        /** How each line ends. */
        public readonly LineEnd $lineEnd;

        /**
         * Each level indented by `indent`, a number of spaces or `'tab'`, and each line ended by
         * `line_end`.
         *
         * @throws ValueError for a number below 0 or a text other than `'tab'`
         */
        public function __construct(int|string|null $indent = 2, ?LineEnd $line_end = LineEnd::Lf) {}
    }

    /** JSON as RFC 8259 defines it, read as the crate reads it. Its methods are static. */
    final class Json
    {
        private function __construct() {}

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
        ): Document {}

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
        ): Document {}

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
        ): Document {}

        /**
         * What `text` says, as {@see Document::value()} gives it.
         *
         * @throws JsonError as {@see Json::parseUnique()}
         */
        public static function read(#[SensitiveParameter] string $text, ?Limits $limits = null): mixed {}

        /** `text` written as a JSON string, its quotes among it, as `JSON.stringify` writes one. */
        public static function quoted(#[SensitiveParameter] string $text): string {}

        /**
         * `value` as ECMAScript writes a double, as `JSON.stringify` and RFC 8785 write a number: its
         * shortest digits that read back as it, and `0` for either zero. Null for a value that is no
         * number or is infinite, which JSON writes no number for.
         */
        public static function number(float $value): ?string {}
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

        private function __construct() {}

        /**
         * Every value, in the order it starts in the text, the document's own first.
         *
         * @return non-empty-list<Node>
         */
        public function values(): array {}

        /** The value the text is. */
        public function root(): Node {}

        /**
         * What the text says: `null`, a bool, a string, a {@see JsonNumber}, a list, or a
         * {@see JsonObject}.
         *
         * @throws JsonError {@see Reason::Repeated} where an object has a key twice
         */
        public function value(): mixed {}

        /** The value `pointer` names, where there is one. */
        public function pointed(Pointer $pointer): ?Node {}

        /**
         * The text written as RFC 8785 writes it.
         *
         * @throws JsonError {@see Reason::Repeated}, {@see Reason::Overflow} or {@see Reason::Inexact}
         */
        public function canonical(?Integers $integers = null): string {}

        /**
         * Replaces the value `path` names with `value`, written as this document writes one.
         *
         * @param list<string|int> $path
         * @throws JsonError where the path leads nowhere, the value is not spelled so, or the text would pass
         *                   the limits
         */
        public function set(array $path, #[SensitiveParameter] NewValue $value): Edits {}

        /**
         * Sets the value `path` names, adding the keys on the way that are missing.
         *
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::set()}
         */
        public function put(array $path, #[SensitiveParameter] NewValue $value): Edits {}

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
        ): Edits {}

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
        ): Edits {}

        /**
         * Takes out the member or element `path` names.
         *
         * @param list<string|int> $path
         * @throws JsonError where the path leads nowhere
         */
        public function remove(array $path): Edits {}

        /**
         * Gives the member `path` names the key `key`.
         *
         * @param list<string|int> $path
         * @throws JsonError where the path leads to no member, or the key is taken
         */
        public function rename(array $path, #[SensitiveParameter] string $key): Edits {}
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

        private function __construct() {}

        /**
         * The path to it from the document's own value.
         *
         * @return list<string|int>
         */
        public function path(): array {}

        /** Its key, where it is the value of a member of an object. */
        public function key(): ?Key {}

        /** What its key says, and `''` for an element or the document's own value. */
        public function name(): string {}

        /** What a string says, a number as it is written, or a bool; `null` for any other value. */
        public function said(): string|bool|null {}

        /**
         * Its members' values or its elements, in order.
         *
         * @return list<Node>
         */
        public function children(): array {}

        /** What it says: `null`, a bool, a string, a {@see JsonNumber}, a list, or a {@see JsonObject}. */
        public function value(): mixed {}

        /** The pointer that names it. */
        public function pointer(): Pointer {}

        /** The nanoseconds a number counts in `unit`, as a decimal text, or `null` where it counts none. */
        public function nanoseconds(TimeUnit $unit): ?string {}

        /**
         * It written as RFC 8785 writes it.
         *
         * @throws JsonError {@see Reason::Repeated}, {@see Reason::Overflow} or {@see Reason::Inexact}
         */
        public function canonical(?Integers $integers = null): string {}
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

        private function __construct() {}

        /** What it says, its escapes read. */
        public function name(): string {}
    }

    /** A number, as it is written. */
    final class JsonNumber
    {
        public function __construct(#[SensitiveParameter] string $written) {}

        /** The number as it is written. */
        public function written(): string {}
    }

    /** An object's members, in the order they are written, each key once, with its last value. */
    final class JsonObject
    {
        private function __construct() {}

        /** The value of the member `name`, or `null` where it has none. */
        public function member(#[SensitiveParameter] string $name): mixed {}

        /** Whether it has the member `name`, `null` or not. */
        public function has(#[SensitiveParameter] string $name): bool {}

        /**
         * Each member, `[key, value]`, in the order the keys are first written.
         *
         * @return list<array{string, mixed}>
         */
        public function members(): array {}
    }

    /** A JSON Pointer (RFC 6901). Its tokens are read through methods. */
    final class Pointer
    {
        private function __construct() {}

        /** The pointer to the whole document. */
        public static function root(): self {}

        /**
         * `text` read as a pointer within `limits`.
         *
         * @throws PointerError where it is too long or too deep, does not start with `/`, or holds a broken escape
         */
        public static function parse(#[SensitiveParameter] string $text, ?Limits $limits = null): self {}

        /** The pointer one token deeper. */
        public function child(#[SensitiveParameter] string $token): self {}

        /**
         * The tokens, from the outermost, as they read.
         *
         * @return list<string>
         */
        public function tokens(): array {}

        /** Whether it names the whole document. */
        public function isRoot(): bool {}

        /** The pointer as RFC 6901 writes it, each token escaped. */
        public function __toString(): string {}
    }

    /** A value to write. Nothing of it is shown. Only its factories make one. */
    final class NewValue
    {
        private function __construct() {}

        /** `null`. */
        public static function null(): self {}

        /** `true` or `false`. */
        public static function bool(bool $value): self {}

        /** A number, as it is to be written. */
        public static function number(#[SensitiveParameter] string $written): self {}

        /** A string, as it reads. */
        public static function string(#[SensitiveParameter] string $text): self {}

        /**
         * An array of `items`, in their order.
         *
         * @param list<NewValue> $items
         * @throws TypeError where an item is not a {@see NewValue}
         */
        public static function array(#[SensitiveParameter] array $items): self {}

        /**
         * An array of the strings `texts`, in their order.
         *
         * @param list<string> $texts
         */
        public static function strings(#[SensitiveParameter] array $texts): self {}

        /**
         * An object of `members`, each `[key, value]`, in their order.
         *
         * @param list<array{string, NewValue}> $members
         * @throws TypeError where a member is not a key and a {@see NewValue}
         */
        public static function object(#[SensitiveParameter] array $members): self {}

        /** A value written as JSON already, put in as it is. */
        public static function raw(#[SensitiveParameter] string $text): self {}

        /** It written as compact JSON, as `JSON.stringify` writes it. */
        public function compact(): string {}

        /**
         * It laid out over lines, each level indented by `indent` and each line ended by `line_end`.
         *
         * @throws ValueError for an indent below 0 or a text other than `'tab'`
         */
        public function indented(int|string|null $indent = 2, ?LineEnd $line_end = LineEnd::Lf): string {}
    }

    /** The changes to one text, each with the bytes it replaces. */
    final class Edits
    {
        private function __construct() {}

        /**
         * The changes, in the order they are made.
         *
         * @return list<Replacement>
         */
        public function replacements(): array {}

        /** Whether there is no change. */
        public function isEmpty(): bool {}

        /**
         * `text` with the changes made.
         *
         * @throws JsonError {@see Reason::Range} where a change does not fit the text
         */
        public function apply(#[SensitiveParameter] string $text): string {}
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

        private function __construct() {}

        /** What it puts in their place. */
        public function text(): string {}
    }

    /** A text edited one edit after another, each planned on the text as the ones before it left it. */
    final class Session
    {
        /**
         * A session on `text`, read and edited within `limits`, and with `layout` where it shows none.
         *
         * @throws JsonError where `text` is not JSON within the limits
         */
        public function __construct(
            #[SensitiveParameter]
            string $text,
            ?Limits $limits = null,
            ?Layout $layout = null,
        ) {}

        /** The text as the edits have left it. */
        public function text(): string {}

        /** The text as it was given. */
        public function original(): string {}

        /** Every change the session has made, as the bytes each replaces of the text as it was given. */
        public function edits(): Edits {}

        /**
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::set()}
         */
        public function set(array $path, #[SensitiveParameter] NewValue $value): void {}

        /**
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::put()}
         */
        public function put(array $path, #[SensitiveParameter] NewValue $value): void {}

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
        ): void {}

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
        ): void {}

        /**
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::remove()}
         */
        public function remove(array $path): void {}

        /**
         * @param list<string|int> $path
         * @throws JsonError as {@see Document::rename()}
         */
        public function rename(array $path, #[SensitiveParameter] string $key): void {}
    }

    /** A JSON-RPC call to write. */
    final class RpcCall
    {
        /** A call of `method` in `version`, with no parameters and no id. */
        public function __construct(RpcVersion $version, string $method) {}

        /**
         * The same call, with positional parameters.
         *
         * @param list<NewValue> $params
         */
        public function withPositional(#[SensitiveParameter] array $params): self {}

        /**
         * The same call, with named parameters, each `[name, value]`.
         *
         * @param list<array{string, NewValue}> $params
         */
        public function withNamed(#[SensitiveParameter] array $params): self {}

        /** The same call, with the id `id`. */
        public function withId(string|JsonNumber|null $id): self {}

        /** Whether it is answered with nothing. */
        public function isNotification(): bool {}

        /** It written as compact JSON. */
        public function compact(): string {}
    }

    /** An error a server answers with. */
    final class RpcFailure
    {
        /** The code of a text that is no JSON. */
        public const int PARSE_ERROR = -32_700;

        /** The code of a request that is no JSON-RPC request. */
        public const int INVALID_REQUEST = -32_600;

        /** The code of a method the server does not have. */
        public const int METHOD_NOT_FOUND = -32_601;

        /** The code of parameters the method does not take. */
        public const int INVALID_PARAMS = -32_602;

        /** The code of an error within the server. */
        public const int INTERNAL_ERROR = -32_603;

        /** Its code. */
        public readonly int $code;

        /** The error of `code`, saying `message`. */
        public function __construct(int $code, string $message) {}

        /** The error of a text that is no JSON, as the specification words it. */
        public static function parseError(): self {}

        /** The error of a request that is no JSON-RPC request, as the specification words it. */
        public static function invalidRequest(): self {}

        /** The error of a method the server does not have, as the specification words it. */
        public static function methodNotFound(): self {}

        /** The error of parameters the method does not take, as the specification words it. */
        public static function invalidParams(): self {}

        /** The error within the server, as the specification words it. */
        public static function internalError(): self {}

        /** The same error, with `data`. */
        public function withData(#[SensitiveParameter] NewValue $data): self {}

        /** Its message. */
        public function message(): string {}
    }

    /** A reply a server writes. */
    final class RpcReply
    {
        private function __construct() {}

        /** The reply to the call of `id`, with its result. */
        public static function result(
            RpcVersion $version,
            string|JsonNumber|null $id,
            #[SensitiveParameter]
            NewValue $result,
        ): self {}

        /** The reply to the call of `id`, with an error. */
        public static function error(RpcVersion $version, string|JsonNumber|null $id, RpcFailure $failure): self {}

        /** It written as compact JSON. */
        public function compact(): string {}
    }

    /** A call a server received. */
    final class RpcRequest
    {
        /** The version it is written in. */
        public readonly RpcVersion $version;

        /** The method it calls. */
        public readonly string $method;

        /** Whether it is answered with nothing. */
        public readonly bool $notification;

        private function __construct() {}

        /** Its parameters, where it has them. */
        public function params(): ?Node {}

        /** Its id, or `null` where it has none, which {@see RpcRequest::hasId()} tells apart. */
        public function id(): string|JsonNumber|null {}

        /** Whether it has an id, `null` among them. */
        public function hasId(): bool {}
    }

    /** The error an answer holds. */
    final class RpcFault
    {
        private function __construct() {}

        /** Its code, where it is an integer. */
        public function code(): ?int {}

        /** Its message, where it is a string. */
        public function message(): ?string {}

        /** Its data, where it has some. */
        public function data(): ?Node {}

        /** The `error` value itself. */
        public function node(): Node {}
    }

    /** What a client was answered. */
    final class RpcAnswer
    {
        /** The version it is written in. */
        public readonly RpcVersion $version;

        private function __construct() {}

        /** Its id, or `null` where it has none, which {@see RpcAnswer::hasId()} tells apart. */
        public function id(): string|JsonNumber|null {}

        /** Whether it has an id, `null` among them. */
        public function hasId(): bool {}

        /** Its result, where it is a success. */
        public function result(): ?Node {}

        /** Its fault, where it is an error. */
        public function fault(): ?RpcFault {}
    }

    /**
     * An envelope that is no JSON-RPC one. Where the extension carries `problem`, it explains itself as
     * the problem its reader sees.
     */
    final class RpcInvalid implements Explain
    {
        /** What is wrong. */
        public readonly RpcFlaw $reason;

        /** The byte of the text the flaw is at. */
        public readonly int $at;

        /** The version a reply is written in. */
        public readonly RpcVersion $version;

        private function __construct() {}

        /** What is wrong, in `snake_case`. */
        public function kind(): string {}

        /** Its id, or `null` where none was read, which {@see RpcInvalid::hasId()} tells apart. */
        public function id(): string|JsonNumber|null {}

        /** Whether an id was read, `null` among them. */
        public function hasId(): bool {}

        /** The reply a server answers it with, as compact JSON. */
        public function reply(): string {}

        /**
         * This envelope, explained as the problem `code`: what happened, what it means and what to do,
         * with its flaw and where it is as the detail, never what it says.
         */
        public function explain(Code $code): Problem {}
    }

    /** One envelope, or a batch of them, as they were written. */
    final class RpcBatched
    {
        /** Whether the text is a batch. */
        public readonly bool $isBatch;

        private function __construct() {}

        /** @return list<RpcRequest|RpcAnswer|RpcInvalid> each envelope, in order */
        public function items(): array {}
    }

    /** What a server received and what a client was answered, and replies in one batch. */
    final class Rpc
    {
        private function __construct() {}

        /** The requests `document` holds: one envelope or a batch of them. */
        public static function requests(Document $document): RpcBatched {}

        /** The answers `document` holds: one envelope or a batch of them. */
        public static function answers(Document $document): RpcBatched {}

        /**
         * The calls or replies `written` as one batch, or `null` for none.
         *
         * @param list<string> $written
         */
        public static function batch(array $written): ?string {}
    }
}
