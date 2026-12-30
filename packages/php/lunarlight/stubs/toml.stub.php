<?php

// The classes ext-lunarlight registers for `toml`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Toml\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Toml {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * What is wrong, by the name every language has for it: the bounds of a file, a path the file
     * does not have, and each reason a TOML reader, or a program of a setting, refuses a file for.
     */
    enum Reason: string
    {
        /** The file is longer than the limits allow. */
        case TooLarge = 'too_large';

        /** The file has more lines than the limits allow. */
        case TooManyLines = 'too_many_lines';

        /** Lists and tables nest deeper than {@see Toml::MOST_DEPTH}. */
        case TooDeep = 'too_deep';

        /** A key or an item on the path is not there. */
        case NoPath = 'no_path';

        /** The path steps into a value of another kind. */
        case Mismatch = 'mismatch';

        /** The table has the key already. */
        case KeyExists = 'key_exists';

        /** The path names no value of the file a section is taken from. */
        case NoSource = 'no_source';

        /**
         * The path names no section of the file one is taken from: it steps into a value of
         * another kind there, or names one.
         */
        case SourceMismatch = 'source_mismatch';

        /** The file is no TOML. */
        case Toml = 'toml';

        /** A program refuses a setting of the file. */
        case RefusedSetting = 'refused_setting';

        /** The file sets a key twice. */
        case DuplicateKey = 'duplicate_key';

        /** A program takes no setting of that name. */
        case UnknownField = 'unknown_field';

        /** A setting a program needs is not there. */
        case MissingField = 'missing_field';

        /** A program's setting is set twice. */
        case DuplicateField = 'duplicate_field';

        /** A setting is of a type the program does not take. */
        case InvalidType = 'invalid_type';

        /** A setting is a value the program does not take. */
        case InvalidValue = 'invalid_value';

        /** A setting holds more or fewer items than the program takes. */
        case InvalidLength = 'invalid_length';

        /** A setting names a case the program does not have. */
        case UnknownVariant = 'unknown_variant';
    }

    /** What a value is, by the name every language has for it. */
    enum ValueKind: string
    {
        /** A string. */
        case Text = 'text';

        /** An integer of 64 bits. */
        case Integer = 'integer';

        /** `true` or `false`. */
        case Bool = 'bool';

        /** An array. */
        case List = 'list';

        /** A table, written as a section where a header can open it. */
        case Table = 'table';

        /** A table written in braces wherever it is set. */
        case Inline = 'inline';
    }

    /** What a word written without quotes is, where it is spelt as TOML spells one. */
    enum Spelt: string
    {
        /** `true` or `false`. */
        case Bool = 'bool';

        /** An integer, in any base TOML writes one in. */
        case Integer = 'integer';

        /** A float, `inf` and `nan` among them. */
        case Float = 'float';

        /** A date and a time with its offset. */
        case OffsetDateTime = 'offset_date_time';

        /** A date and a time of no offset. */
        case LocalDateTime = 'local_date_time';

        /** A date alone. */
        case LocalDate = 'local_date';

        /** A time alone. */
        case LocalTime = 'local_time';
    }

    /**
     * Why a file is not read or not changed: what is wrong, and where, as an editor counts. It
     * holds nothing of the file but the key path of the setting it is about, which is behind
     * `path()`: neither its message nor a dump says it, and `withPath()` says both to the file's
     * author.
     */
    final class TomlError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /**
         * Where it is, in bytes from the start of the file, or `null` where what was asked is the
         * reason, or a TOML reader named no place.
         */
        public readonly ?int $at;

        /** The line of the file it is on, counted from 1. It is no `$line`, which is PHP's. */
        public readonly ?int $fileLine;

        /** The column it is in, counted from 1 in characters. */
        public readonly ?int $column;

        /** How to put it right, where a refusal of a TOML reader or of a program says how. */
        public readonly ?string $fix;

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
         * The key path of the setting it is about, as the steps `Toml::get()` reaches it by, an item
         * of an array its index from `0`, or `null` where it is about none.
         *
         * @return ?list<string>
         */
        public function path(): ?array
        {
        }

        /** The message with the key path of the setting it is about, for the file's author. */
        public function withPath(): string
        {
        }

        /**
         * What a TOML reader refused `text` for, as it said it in `message`: the bytes from `start`
         * to `end` it names, or none where either is left out.
         *
         * @throws ValueError where `start` or `end` is below 0
         */
        public static function refused(
            #[SensitiveParameter]
            string $text,
            #[SensitiveParameter]
            string $message,
            ?int $start = null,
            ?int $end = null,
        ): TomlError {
        }

        /**
         * A program's refusal of the setting of `text` at `path`, at the place it is written: where
         * the file leaves it out, the deepest table or array on its path the file writes, or the
         * start of the file.
         *
         * @param list<string> $path
         * @throws TypeError where a step is no string
         */
        public static function setting(
            #[SensitiveParameter]
            string $text,
            #[SensitiveParameter]
            array $path,
        ): TomlError {
        }

        /** This error, explained, as the problem `code`. */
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

    /** How much of a file is read. One past a limit is refused whole, and so is an edit that would make one. */
    final class Limits
    {
        /** The most bytes of a file that are read unless the limits say otherwise: 1 MiB. */
        public const int MOST_BYTES = 1048576;

        /** The most lines of a file that are read unless the limits say otherwise. */
        public const int MOST_LINES = 100000;

        /** The reader's own limits, each its `MOST_` constant. */
        public function __construct()
        {
        }

        /** @throws ValueError where `bytes` is below 0 */
        public function bytes(int $bytes): Limits
        {
        }

        /** @throws ValueError where `lines` is below 0 */
        public function lines(int $lines): Limits
        {
        }

        public function mostBytes(): int
        {
        }

        public function mostLines(): int
        {
        }
    }

    /**
     * A value a TOML file holds, of a type every language reads the same way: a float, a date or a
     * time has no one spelling in every language, so reading one answers nothing, and a caller that
     * sets one writes it as text. It may be a credential: a dump shows its kind alone.
     */
    final class Value
    {
        /** What it is. */
        public readonly ValueKind $kind;

        /** Refuses to make one: only its factories do (see `never_made`). */
        public function __construct()
        {
        }

        public static function text(#[SensitiveParameter] string $text): Value
        {
        }

        public static function integer(#[SensitiveParameter] int $integer): Value
        {
        }

        public static function bool(bool $flag): Value
        {
        }

        /**
         * @param list<Value> $items
         * @throws TypeError where an item is no `Value`
         * @throws ValueError where it nests more than one level past {@see Toml::MOST_DEPTH}
         */
        public static function list(#[SensitiveParameter] array $items): Value
        {
        }

        /**
         * A table, a section of its own where a header can open it.
         *
         * @param list<array{string, Value}> $entries
         * @throws TypeError where an entry is no list of a key and a `Value`
         * @throws ValueError where it nests more than one level past {@see Toml::MOST_DEPTH}
         */
        public static function table(#[SensitiveParameter] array $entries): Value
        {
        }

        /**
         * A table written in braces wherever it is set.
         *
         * @param list<array{string, Value}> $entries
         * @throws TypeError where an entry is no list of a key and a `Value`
         * @throws ValueError where it nests more than one level past {@see Toml::MOST_DEPTH}
         */
        public static function inline(#[SensitiveParameter] array $entries): Value
        {
        }

        /** The text of a string, and `null` for any other kind. */
        public function said(): ?string
        {
        }

        /** The integer, and `null` for any other kind. */
        public function number(): ?int
        {
        }

        /** `true` or `false`, and `null` for any other kind. */
        public function flag(): ?bool
        {
        }

        /** @return list<Value> the items of an array, and none for any other kind */
        public function items(): array
        {
        }

        /** @return list<array{string, Value}> the entries of a table, in order, and none for any other kind */
        public function entries(): array
        {
        }

        /** Whether the two say the same: a table equal to another of the same keys in the same order. */
        public function equals(Value $other): bool
        {
        }
    }

    /**
     * A TOML file, such as a manifest or a file of settings a person wrote. Each edit changes the
     * file in place, and one that is refused changes nothing. A path is a list of steps, each a key
     * of a table or, where the value is an array, an index in decimal digits from `0`. The file may
     * hold credentials, so it is reached through `text()` alone, and a dump shows nothing of it.
     */
    final class Toml
    {
        /** The most lists and tables nest, a list or a table in no other one deep. */
        public const int MOST_DEPTH = 80;

        /** Refuses to make one: only `read()` does (see `never_made`). */
        public function __construct()
        {
        }

        /** @throws TomlError for a file past `limits`, too deep, or one a TOML reader refuses */
        public static function read(#[SensitiveParameter] string $text, ?Limits $limits = null): Toml
        {
        }

        /** The TOML basic string `text` is written as, on one line between double quotes. */
        public static function quoted(#[SensitiveParameter] string $text): string
        {
        }

        /** The value `word`, written without quotes, holds: a bool or an integer, or `null`. */
        public static function bare(string $word): ?Value
        {
        }

        /** What `word`, written without quotes, is where TOML spells one so, or `null`. */
        public static function spelt(string $word): ?Spelt
        {
        }

        /** The file as it is: as it was read, with every change made since. */
        public function text(): string
        {
        }

        /** The file as it was read, before any change. */
        public function original(): string
        {
        }

        /**
         * The value at `path`, the file's own table for the empty path, or `null` where it names
         * nothing or a value of no type every language reads alike.
         *
         * @param list<string> $path
         */
        public function get(#[SensitiveParameter] array $path): ?Value
        {
        }

        /**
         * Every value the file sets that is no table and no item of an array, in the order the file
         * sets them, each its path and its `Value`, or `null` for one of no type every language
         * reads alike.
         *
         * @return list<array{list<string>, ?Value}>
         */
        public function settings(): array
        {
        }

        /**
         * @param list<string> $path
         * @return ?list<string> the keys of the table at `path`, in order, or `null` for no table
         */
        public function keys(#[SensitiveParameter] array $path): ?array
        {
        }

        /**
         * How many items the array or the array of tables at `path` holds, or `null`.
         *
         * @param list<string> $path
         */
        public function len(#[SensitiveParameter] array $path): ?int
        {
        }

        /**
         * @param list<string> $path
         * @return ?array{start: int, end: int} the bytes the value at `path` is written in
         */
        public function span(#[SensitiveParameter] array $path): ?array
        {
        }

        /**
         * Whether the file writes what `path` names as sections under headers, or on a key's line,
         * or `null` where it names nothing.
         *
         * @param list<string> $path
         */
        public function sectioned(#[SensitiveParameter] array $path): ?bool
        {
        }

        /** @throws TomlError of `toml` at the first word written without quotes that TOML does not spell */
        public function spelling(): void
        {
        }

        /**
         * @param list<string> $path
         * @throws TomlError of `no_path`, `mismatch`, `too_deep` or a bound
         */
        public function set(#[SensitiveParameter] array $path, #[SensitiveParameter] Value $value): void
        {
        }

        /**
         * @param list<string> $path
         * @throws TomlError as `set()`, but for a key that is not there
         */
        public function put(#[SensitiveParameter] array $path, #[SensitiveParameter] Value $value): void
        {
        }

        /**
         * @param list<string> $path
         * @throws TomlError as `set()`, and `key_exists`
         */
        public function insert(
            #[SensitiveParameter]
            array $path,
            #[SensitiveParameter]
            string $key,
            #[SensitiveParameter]
            Value $value,
        ): void {
        }

        /**
         * @param list<string> $path
         * @throws TomlError as `insert()`
         * @throws ValueError where `index` is below 0
         */
        public function insertAt(
            #[SensitiveParameter]
            array $path,
            int $index,
            #[SensitiveParameter]
            string $key,
            #[SensitiveParameter]
            Value $value,
        ): void {
        }

        /**
         * @param list<string> $path
         * @throws TomlError as `set()`
         */
        public function remove(#[SensitiveParameter] array $path): void
        {
        }

        /**
         * @param list<string> $path
         * @throws TomlError as `set()`, and `key_exists`
         */
        public function rename(#[SensitiveParameter] array $path, #[SensitiveParameter] string $key): void
        {
        }

        /**
         * @param list<string> $path
         * @throws TomlError as `set()`
         */
        public function clear(#[SensitiveParameter] array $path): void
        {
        }

        /**
         * @param list<string> $path
         * @throws TomlError as `put()`
         */
        public function push(#[SensitiveParameter] array $path, #[SensitiveParameter] Value $value): void
        {
        }

        /**
         * @param list<string> $path
         * @throws TomlError as `set()`
         */
        public function comment(#[SensitiveParameter] array $path, #[SensitiveParameter] string $comment): void
        {
        }

        /**
         * Splices the table at `from_path` of `from` in at `path`. `from` may be this file.
         *
         * @param list<string> $path
         * @param list<string> $from_path
         * @throws TomlError as `put()`, and `no_source` or `source_mismatch` where `$from_path`
         *                   names no table of `$from`
         */
        public function splice(
            #[SensitiveParameter]
            array $path,
            Toml $from,
            #[SensitiveParameter]
            array $from_path,
        ): void {
        }
    }
}
