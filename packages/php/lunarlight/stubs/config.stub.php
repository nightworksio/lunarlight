<?php

// The classes ext-lunarlight registers for `config`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Config\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Config {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Yaml\Options;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * Why a file is not read or not changed: what is wrong, by the name every language has for it,
     * and where, as an editor counts.
     *
     * It holds nothing of the file but the key path of the setting it is about, which is behind a
     * method: neither its message nor a dump says it, and `with_path()` says both to the file's
     * author.
     */
    final class ConfigError extends RuntimeException implements Explain, Refusal
    {
        /**
         * What is wrong, such as `no_path`, `key_exists` or `too_large`: a name of this
         * component's, or the one the reader of the file's own format, YAML's, TOML's or JSON's,
         * has for its refusal. A file of any format past its bytes, its lines or its depth is
         * `too_large`, `too_many_lines` or `too_deep`.
         */
        public readonly string $reason;

        /**
         * Where it is, in bytes from the start of the file, or nothing where what was asked is the
         * reason.
         */
        public readonly ?int $at;

        /**
         * The line of the file it is on, counted from 1. It is no `$line`, which an exception holds
         * for the line of PHP it was made on.
         */
        public readonly ?int $fileLine;

        /** The column it is in, counted from 1 in characters. */
        public readonly ?int $column;

        /** How to put it right, for the file's author, where a refusal of the TOML says how. */
        public readonly ?string $fix;

        private function __construct()
        {
        }

        /**
         * The key path of the setting it is about, as the steps {@see Path::get()} reaches it by,
         * where it is about one.
         *
         * @return list<string>|null
         */
        public function path(): ?array
        {
        }

        /**
         * The message with the key path of the setting it is about, for the file's author: `line 3,
         * column 5, setting server.port: …`.
         */
        public function withPath(): string
        {
        }

        /**
         * Whether the file, or what was to be written into it, passed a bound the caller may raise,
         * rather than being wrong: `too_large`, `too_many_lines` or `too_deep` in any format, or a
         * bound of YAML's own on how many values it holds and how long they say it is.
         */
        public function isBound(): bool
        {
        }

        /** What is wrong, in `snake_case`: the name it has in every language. */
        public function kind(): string
        {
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

    /**
     * How much of a file is read. One past a limit is refused whole, and so is an edit that would
     * make one. Each setting answers new limits.
     */
    final class Limits
    {
        /** The most bytes of a file that are read unless the limits say otherwise: 1 MiB. */
        public const int MOST_BYTES = 1 << 20;

        /** The most lines of a file that are read unless the limits say otherwise. */
        public const int MOST_LINES = 100_000;

        /**
         * The reader's own limits, each its `MOST_` constant, and a YAML file within
         * `Lunarlight\Yaml\Options`' own.
         */
        public function __construct()
        {
        }

        /**
         * The same limits, reading at most `bytes` bytes of a file.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function bytes(int $bytes): self
        {
        }

        /**
         * The same limits, reading at most `lines` lines of a file.
         *
         * @throws ValueError where `lines` is below 0
         */
        public function lines(int $lines): self
        {
        }

        /**
         * The same limits, reading a YAML file within `yaml`, whose bounds count what its aliases
         * expand to.
         */
        public function yaml(Options $yaml): self
        {
        }

        /** The most bytes of a file that are read. */
        public function mostBytes(): int
        {
        }

        /** The most lines of a file that are read. */
        public function mostLines(): int
        {
        }
    }

    /**
     * A value of an environment file, which may be a credential: a dump shows whether it refers to
     * another and whether it inherits, and never what it says.
     */
    final class DotenvValue
    {
        /** Whether Compose expands a reference in it. */
        public readonly bool $refers;

        /**
         * Whether the file names the key alone, so Compose takes its value from the environment it
         * runs in; its text is then empty.
         */
        public readonly bool $inherits;

        private function __construct()
        {
        }

        /** The value, its quotes and escapes read, and every reference as it is written. */
        public function text(): string
        {
        }
    }

    /**
     * An environment file as Compose reads it, edited a value at a time, with every other byte as
     * it was. An edit that is refused changes nothing.
     */
    final class Dotenv
    {
        private function __construct()
        {
        }

        /**
         * The environment file `text`. A line that is no setting is kept as it is.
         *
         * @throws ConfigError for a file past `limits`
         */
        public static function read(#[SensitiveParameter] string $text, ?Limits $limits = null): self
        {
        }

        /** The file as it is: as it was read, with every change made since. */
        public function text(): string
        {
        }

        /** The value of `key`, the last where the file sets it more than once. */
        public function get(string $key): ?DotenvValue
        {
        }

        /**
         * Every key the file sets, in its order, a key set twice twice.
         *
         * @return list<string>
         */
        public function keys(): array
        {
        }

        /**
         * Every setting, in the file's order: its key and its value.
         *
         * @return list<array{string, DotenvValue}>
         */
        public function settings(): array
        {
        }

        /**
         * Sets `key`, which the file sets, to `value`, where it is set last, which is the setting
         * the program reads.
         *
         * @throws ConfigError of kind `no_path` where the file does not set it, and for a file it
         *                     would make past the limits
         */
        public function set(string $key, #[SensitiveParameter] string $value): void
        {
        }

        /**
         * Sets `key` to `value`, and adds it where the file does not set it.
         *
         * @throws ConfigError where the key cannot be written, and for a file it would make past
         *                     the limits
         */
        public function put(string $key, #[SensitiveParameter] string $value): void
        {
        }

        /**
         * Adds `key`, which the file does not set, with `value`.
         *
         * @throws ConfigError of kind `key_exists` where the file sets it, and for a file it would
         *                     make past the limits
         */
        public function insert(string $key, #[SensitiveParameter] string $value): void
        {
        }

        /**
         * Takes out every line that sets `key`, so that no value a later one hid comes back.
         *
         * @throws ConfigError of kind `no_path` where the file does not set it
         */
        public function remove(string $key): void
        {
        }

        /**
         * Takes out the last setting of `key` alone, the one that is read, and keeps every one before
         * it: where the file sets `key` more than once, the value it hid comes back.
         *
         * @throws ConfigError as {@see Dotenv::remove()}
         */
        public function removeLast(string $key): void
        {
        }

        /**
         * Gives every line that sets `key` the key `to`.
         *
         * @throws ConfigError of kind `no_path` where the file does not set `key`, and `key_exists`
         *                     where it sets `to`
         */
        public function rename(string $key, string $to): void
        {
        }
    }

    /** What an INI value is. */
    enum IniKind: string
    {
        /** Text. */
        case Text = 'text';

        /** A list, each item a value of its own. */
        case List = 'list';

        /** Bytes, `@ByteArray(…)`. */
        case Bytes = 'bytes';

        /** A rectangle, `@Rect(…)`: its place, its width and its height. */
        case Rect = 'rect';

        /** A size, `@Size(…)`: its width and its height. */
        case Size = 'size';

        /** A point, `@Point(…)`. */
        case Point = 'point';

        /** No value, `@Invalid()`. */
        case Invalid = 'invalid';

        /** Qt's binary stream of another type, kept as it is written. */
        case Kept = 'kept';
    }

    /**
     * A value of an INI file, as Qt's settings read one. It may be a credential: a dump shows its
     * kind alone.
     */
    final class IniValue
    {
        /** What it is. */
        public readonly IniKind $kind;

        private function __construct()
        {
        }

        /** The text `text`. */
        public static function text(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The list of `items`, each an `IniValue` and none a list.
         *
         * @param list<IniValue> $items
         * @throws TypeError where an item is no `IniValue`
         */
        public static function list(#[SensitiveParameter] array $items): self
        {
        }

        /** The bytes `bytes`. */
        public static function bytes(#[SensitiveParameter] string $bytes): self
        {
        }

        /**
         * The rectangle at `x`, `y` of `width` and `height`.
         *
         * @throws ValueError for a number past what 32 bits hold
         */
        public static function rect(int $x, int $y, int $width, int $height): self
        {
        }

        /**
         * The size of `width` and `height`.
         *
         * @throws ValueError for a number past what 32 bits hold
         */
        public static function size(int $width, int $height): self
        {
        }

        /**
         * The point `x`, `y`.
         *
         * @throws ValueError for a number past what 32 bits hold
         */
        public static function point(int $x, int $y): self
        {
        }

        /** No value. */
        public static function invalid(): self
        {
        }

        /**
         * Qt's binary stream of a value of another type, the text `text` it reads as, written back
         * as Qt writes it.
         */
        public static function kept(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The text of a text or of a stream kept, or the bytes of bytes, and nothing for any other
         * kind.
         */
        public function said(): ?string
        {
        }

        /**
         * The items of a list, and none for any other kind.
         *
         * @return list<IniValue>
         */
        public function items(): array
        {
        }

        /**
         * The numbers of a rectangle, a size or a point, and none for any other kind.
         *
         * @return list<int>
         */
        public function numbers(): array
        {
        }
    }

    /**
     * An INI file as Qt's settings read it, edited a value at a time, with every other byte as it
     * was. A key's groups are parted by `/`, and a key above every header is in the section null.
     * An edit that is refused changes nothing.
     */
    final class Ini
    {
        private function __construct()
        {
        }

        /**
         * The INI file `text`.
         *
         * @throws ConfigError for a file past `limits`
         */
        public static function read(#[SensitiveParameter] string $text, ?Limits $limits = null): self
        {
        }

        /** The file as it is: as it was read, with every change made since. */
        public function text(): string
        {
        }

        /** The value of `key` in `section`, the last where the file sets it more than once. */
        public function get(?string $section, string $key): ?IniValue
        {
        }

        /**
         * The name of every section header, in the file's order, a section written twice twice, and
         * null for `General`. The keys above every header are in no section, and no header names them.
         *
         * @return list<?string>
         */
        public function sections(): array
        {
        }

        /**
         * Every setting, in the file's order: its section, its key and its value.
         *
         * @return list<array{?string, string, IniValue}>
         */
        public function settings(): array
        {
        }

        /**
         * Sets `key` in `section`, or in none where it is null, which the file sets, to `value`,
         * where it is set last, which is the setting the program reads.
         *
         * @throws ConfigError of kind `no_path` where the file does not set it, and for a file it
         *                     would make past the limits
         */
        public function set(?string $section, string $key, #[SensitiveParameter] IniValue $value): void
        {
        }

        /**
         * Sets `key` in `section`, or in none where it is null, to `value`, and adds it where the
         * file does not set it.
         *
         * @throws ConfigError where the key cannot be written, and for a file it would make past
         *                     the limits
         */
        public function put(?string $section, string $key, #[SensitiveParameter] IniValue $value): void
        {
        }

        /**
         * Adds `key` in `section`, or in none where it is null, which the file does not set, with
         * `value`.
         *
         * @throws ConfigError of kind `key_exists` where the file sets it, and for a file it would
         *                     make past the limits
         */
        public function insert(?string $section, string $key, #[SensitiveParameter] IniValue $value): void
        {
        }

        /**
         * Takes out every line that sets `key` in `section`, or in none where it is null, so that
         * no value a later one hid comes back.
         *
         * @throws ConfigError of kind `no_path` where the file does not set it
         */
        public function remove(?string $section, string $key): void
        {
        }

        /**
         * Gives every line that sets `key` in `section`, or in none where it is null, the key `to`.
         *
         * @throws ConfigError of kind `no_path` where the file does not set `key`, and `key_exists`
         *                     where it sets `to`
         */
        public function rename(?string $section, string $key, string $to): void
        {
        }
    }

    /** What a value of a PHP file's array is. */
    enum PhpKind: string
    {
        /** A string that says a text. */
        case Text = 'text';

        /** An array. */
        case Array = 'array';

        /** Any other expression, kept as the file writes it. */
        case Expression = 'expression';
    }

    /** A value of a PHP file's array. It may be a credential: a dump shows its kind alone. */
    final class PhpValue
    {
        /** What it is. */
        public readonly PhpKind $kind;

        private function __construct()
        {
        }

        /** The string that says `text`. */
        public static function text(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The array of `entries`, each a list of its key and its `PhpValue`: a key that is null is
         * one PHP gives.
         *
         * A value is built a level at a time, each over a copy of those within it, so one whose
         * arrays nest past `Php::MOST_DEPTH`, which no file may hold, is refused as it is built,
         * before it is deep enough to cost time that grows with the square of its depth.
         *
         * @param list<array{?string, PhpValue}> $entries
         * @throws TypeError where an entry is no such list
         * @throws ConfigError of kind `too_deep` where its arrays nest past `Php::MOST_DEPTH`
         */
        public static function array(#[SensitiveParameter] array $entries): self
        {
        }

        /** Any other expression, which is only ever kept: one written is refused. */
        public static function expression(): self
        {
        }

        /** The text a string says, and nothing for any other kind. */
        public function said(): ?string
        {
        }

        /**
         * The entries of an array, in the order PHP holds them: the key of each, null where it is
         * not known before the file runs, and its value. None for any other kind.
         *
         * @return list<array{?string, PhpValue}>
         */
        public function entries(): array
        {
        }
    }

    /**
     * A PHP file that returns an array, such as an application's settings or a language's
     * translations. It is never run: a value that is neither a string nor an array is kept as
     * written. An edit that is refused changes nothing.
     */
    final class Php
    {
        /** The most arrays nest in a file that is read. */
        public const int MOST_DEPTH = 80;

        private function __construct()
        {
        }

        /**
         * The PHP file `text`.
         *
         * @throws ConfigError for a file past `limits`, and for one that returns no array written
         *                     in it, nests too deep, or is not PHP
         */
        public static function read(#[SensitiveParameter] string $text, ?Limits $limits = null): self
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
         * The value at `path`, the array the file returns for the empty path, or nothing where the
         * path names nothing.
         *
         * @param list<string> $path
         */
        public function get(array $path): ?PhpValue
        {
        }

        /**
         * Sets the value at `path`, which the file has, to `value`.
         *
         * @param list<string> $path
         * @throws ConfigError of kind `no_path` where the file has no value there, `mismatch` where
         *                     the path steps into one that is no array, `php_expression` for a
         *                     value that holds an expression, and `too_deep` for one whose
         *                     arrays nest past `Php::MOST_DEPTH` with one for each step of the path
         */
        public function set(array $path, #[SensitiveParameter] PhpValue $value): void
        {
        }

        /**
         * Sets the value at `path` to `value`, and adds the keys on the way that are missing.
         *
         * @param list<string> $path
         */
        public function put(array $path, #[SensitiveParameter] PhpValue $value): void
        {
        }

        /**
         * Adds the key `key` with `value` to the array at `path`, after its last element.
         *
         * @param list<string> $path
         */
        public function insert(array $path, string $key, #[SensitiveParameter] PhpValue $value): void
        {
        }

        /**
         * Adds the key `key` with `value` to the array at `path`, at `index` among its elements in
         * the order the file writes them. An element after it written with no key is given the key
         * PHP gave it where PHP would number it otherwise, so that no other key moves.
         *
         * @param list<string> $path
         */
        public function insertAt(array $path, int $index, string $key, #[SensitiveParameter] PhpValue $value): void
        {
        }

        /**
         * Takes out the element at `path`, with the comments above it where it is on lines of its
         * own. One written with no key is taken out of a list, which closes up behind it; the
         * elements after one written with a key keep theirs.
         *
         * @param list<string> $path
         */
        public function remove(array $path): void
        {
        }

        /**
         * Gives the element at `path` the key `key`, in its place. An element after it written with
         * no key is given the key PHP gave it where PHP would number it otherwise, so that no other
         * key moves.
         *
         * @param list<string> $path
         */
        public function rename(array $path, string $key): void
        {
        }
    }

    /** The format of a file a value is reached in. */
    enum Format: string
    {
        /** YAML. */
        case Yaml = 'yaml';

        /** An INI file, as `Ini` reads it. */
        case Ini = 'ini';

        /** An environment file, as `Dotenv` reads it. */
        case Dotenv = 'dotenv';

        /** TOML. */
        case Toml = 'toml';

        /** A PHP file that returns an array, as `Php` reads it. */
        case Php = 'php';

        /** JSON. */
        case Json = 'json';

        /** XML: the text of an element, or the value of an attribute, `@name`. */
        case Xml = 'xml';
    }

    /**
     * A value at a path of a file, reached alike in every format: the steps of `server.auth.token`
     * are `server`, `auth` and `token`. Of static methods alone.
     */
    final class Path
    {
        private function __construct()
        {
        }

        /**
         * The steps of the dotted path `path`, where `\.` is a `.` within a step and `\\` a `\`.
         *
         * @return list<string>
         * @throws ConfigError of kind `path` for an empty step, and for a `\` before anything else
         */
        public static function dotted(string $path): array
        {
        }

        /**
         * The value at `path` of `text`, a file in `format`, as text, or nothing where the file
         * holds no value of one spelling there.
         *
         * @param list<string> $path
         * @throws ConfigError for a path the format cannot name, and for a file it refuses or that
         *                     is past `limits`
         */
        public static function get(
            Format $format,
            #[SensitiveParameter]
            string $text,
            array $path,
            ?Limits $limits = null,
        ): ?string {
        }

        /**
         * `text`, a file in `format`, with the value at `path` set to the text `value`, and every
         * other byte as it was.
         *
         * @param list<string> $path
         */
        public static function set(
            Format $format,
            #[SensitiveParameter]
            string $text,
            array $path,
            #[SensitiveParameter]
            string $value,
            ?Limits $limits = null,
        ): string {
        }
    }

    /**
     * The marks of a caller's regions: the start of the line that opens one and of the line that
     * closes it, each followed by the owner's name, such as `# >>> app: ` and `# <<< app: `.
     */
    final class Regions
    {
        /**
         * The regions whose opening line starts with `opens` and whose closing line starts with
         * `closes`, with `note` after the owner's name on the opening line, and the files they are
         * put into read within `limits`.
         *
         * @throws ConfigError of kind `marks` where either mark is empty or holds a line end, one
         *                     starts the other, or the note holds a line end
         */
        public function __construct(string $opens, string $closes, ?string $note = null, ?Limits $limits = null)
        {
        }

        /** The line that opens `owner`'s region. */
        public function opening(string $owner): string
        {
        }

        /** The line that closes `owner`'s region. */
        public function closing(string $owner): string
        {
        }

        /** What `owner`'s region holds, where `text` has one intact. */
        public function within(#[SensitiveParameter] string $text, string $owner): ?string
        {
        }

        /**
         * The owner of every region `text` holds intact, in order.
         *
         * @return list<string>
         */
        public function owners(#[SensitiveParameter] string $text): array
        {
        }

        /** Whether `text` holds a line that opens a region, intact or not. */
        public function holds(#[SensitiveParameter] string $text): bool
        {
        }

        /** `text` with `owner`'s region taken out, where it has one intact. */
        public function without(#[SensitiveParameter] string $text, string $owner): ?string
        {
        }

        /**
         * `text` with `owner`'s region holding `body`, at the end of the file and in place of any
         * it holds.
         *
         * @throws ConfigError for an owner that is empty or holds a line end, a body with a line
         *                     that starts as a mark, and a file past the limits
         */
        public function put(
            #[SensitiveParameter]
            string $text,
            string $owner,
            #[SensitiveParameter]
            string $body,
        ): string {
        }

        /**
         * `desired` with every region `onDisk` holds intact carried into it.
         *
         * @throws ConfigError for a file past the limits, and a body with a line that starts as a
         *                     mark
         */
        public function carried(#[SensitiveParameter] string $onDisk, #[SensitiveParameter] string $desired): string
        {
        }
    }

    /** Whose a file is, as its first line says. */
    enum Standing: string
    {
        /** The caller wrote it, and nobody has changed it since. */
        case Ours = 'ours';

        /** Somebody changed it since the caller wrote it. */
        case Changed = 'changed';

        /** It is somebody else's. */
        case Unmarked = 'unmarked';
    }

    /** Whose a file is, and what it holds under its marked line where it is the caller's. */
    final class Checked
    {
        /** Whose it is. */
        public readonly Standing $standing;

        private function __construct()
        {
        }

        /** The rest of the file, under the marked line, where it is the caller's and unchanged. */
        public function rest(): ?string
        {
        }
    }

    /**
     * The first line of a file a caller writes whole, which carries the SHA-256 of the rest, so
     * that a file somebody changed is told from one nobody did.
     */
    final class Marker
    {
        /**
         * The marker whose line starts with `prefix`, such as `# app wrote this; sha256 `.
         *
         * @throws ConfigError of kind `marks` where it says nothing or holds a line end
         */
        public function __construct(string $prefix)
        {
        }

        /** `rest` with the marked line before it. */
        public function mark(#[SensitiveParameter] string $rest): string
        {
        }

        /** Whose `text` is. */
        public function check(#[SensitiveParameter] string $text): Checked
        {
        }
    }
}
