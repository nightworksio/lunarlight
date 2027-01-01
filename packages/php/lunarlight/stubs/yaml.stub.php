<?php

// The classes ext-lunarlight registers for `yaml`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Yaml\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Yaml {
    use Countable;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** Why a text was not read, or an edit not made, by the name each has in every language. */
    enum Reason: string
    {
        /** The text is not YAML, or an alias names an anchor its document does not set. */
        case Syntax = 'syntax';

        /** The text holds no document, and one is asked for. */
        case Empty = 'empty';

        /** The text holds a second document, and one is asked for. */
        case Documents = 'documents';

        /** A value is written with a tag, which is not taken. */
        case Tag = 'tag';

        /** A mapping has a merge key, `<<` without quotes, which is not read. */
        case MergeKey = 'merge_key';

        /** A key is a sequence, a mapping or an alias. */
        case Key = 'key';

        /** A mapping has a key twice. */
        case DuplicateKey = 'duplicate_key';

        /** An alias names the value it is inside. */
        case Alias = 'alias';

        /** A plain integer is larger than 64 bits hold. */
        case Overflow = 'overflow';

        /** The text is longer than the limits allow. */
        case TooLarge = 'too_large';

        /** The text nests deeper than the limits allow, aliases expanded. */
        case TooDeep = 'too_deep';

        /** The text holds more values than the options allow, aliases expanded. */
        case TooMany = 'too_many';

        /** The values say more text than the limits allow bytes, aliases expanded. */
        case TooLong = 'too_long';

        /** A path to edit names a key or an index the text does not have. */
        case NoPath = 'no_path';

        /** A path to edit steps into a scalar, or names an item by what is no index. */
        case Mismatch = 'mismatch';

        /** A path to edit names a sequence or a mapping. */
        case NotScalar = 'not_scalar';

        /** A path to edit reaches its value through an alias or an anchor. */
        case Shared = 'shared';

        /** A key would be added to a flow mapping. */
        case Flow = 'flow';

        /** An item cannot be added to a sequence, or taken out, with every other value as it is. */
        case Layout = 'layout';

        /** A key added would be written in more than the 1024 characters a key may take. */
        case LongKey = 'long_key';
    }

    /** How a text value is written, by the word every language spells it with. */
    enum Style: string
    {
        /** Without quotes. */
        case Plain = 'plain';

        /** Between `'`. */
        case Single = 'single';

        /** Between `"`. */
        case Double = 'double';

        /** A block that keeps its line ends, after `|`. */
        case Literal = 'literal';

        /** A block that folds its lines, after `>`. */
        case Folded = 'folded';
    }

    /**
     * What a plain `<<` key is read as: a merge key of YAML 1.1, which the core schema does not have.
     * Written in quotes, `"<<"` is the key `<<` whichever is set, and nothing is ever merged.
     */
    enum MergeKeys: string
    {
        /** Refused as a merge key: the default. */
        case Refused = 'refused';

        /** Read as the key it is written as, as GitHub reads a workflow; a key twice is refused still. */
        case Plain = 'plain';
    }

    /** Which readers a text that {@see Edit} writes is quoted for. How a text is read does not change. */
    enum Quoting: string
    {
        /** Quoted where the core schema of YAML 1.2 reads anything but text: the default. */
        case Core = 'core';

        /**
         * Quoted where YAML 1.1 reads anything but text as well: a boolean such as `no` and `on`, a
         * number such as `1_000` and `1:30`, a date such as `2001-12-14`, `<<` and `=`, and what its
         * readers differ on.
         */
        case Yaml11 = 'yaml_1_1';
    }

    /**
     * Why a text was not read, or an edit not made: the reason, the byte and its line, and the bound
     * the text passed. It never quotes the text. Only the extension makes one. Where the extension
     * carries `problem`, it explains itself as the problem its reader sees.
     */
    final class YamlError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /**
         * The byte it is at, from the start of the text: the start of the value, the key, the alias
         * or the document that is refused, the end of a text that holds no document, or where the
         * text passes its size; for a text that is not YAML, where the parser stopped.
         */
        public readonly int $at;

        /** The line of the text the byte is on, from 1. */
        public readonly int $textLine;

        /**
         * The bound the text passed: for {@see Reason::TooLarge}, {@see Reason::TooDeep},
         * {@see Reason::TooMany} and {@see Reason::TooLong} alone.
         */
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
     * The bytes a text holds at most, and how deep it nests, each alias counted as the value it
     * names. Past one, the text is refused.
     */
    final class Limits
    {
        /** The most bytes of a text that are read, unless the limits say otherwise: 1 MiB. */
        public const int MOST_BYTES = 1_048_576;

        /** The deepest sequences and mappings nest, unless the limits say otherwise. */
        public const int MOST_DEPTH = 64;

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
         * The same limits, reading sequences and mappings at most `depth` within each other.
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

        /** The deepest sequences and mappings nest. */
        public function mostDepth(): int
        {
        }
    }

    /**
     * What a text is read within: its {@see Limits}, how many values, each alias counted as the
     * value it names, whether a tagged scalar is read, and what a plain `<<` key is; and which
     * readers {@see Edit} quotes a text for. Each method answers new options.
     */
    final class Options
    {
        /** The most values a text holds by default, each alias counted as the value it names. */
        public const int VALUES = 100_000;

        /** The limits. */
        public readonly Limits $limits;

        /** The most values, each alias counted as the value it names. */
        public readonly int $values;

        /** Whether a tagged scalar is read. */
        public readonly bool $tags;

        /** What a plain `<<` key is read as. */
        public readonly MergeKeys $mergeKeys;

        /** Which readers {@see Edit} quotes a text for. */
        public readonly Quoting $quoting;

        /**
         * The reader's own options: its limits, {@see Options::VALUES} values, no tag, `<<` refused,
         * and a text quoted for the core schema.
         */
        public function __construct()
        {
        }

        /** The same options, with `limits` in place of these. */
        public function limits(Limits $limits): self
        {
        }

        /**
         * The same options, with at most `values` values, each alias counted as the value it names.
         *
         * @throws ValueError where `values` is below 0
         */
        public function values(int $values): self
        {
        }

        /**
         * The same options, reading a tagged scalar as the text it says, with its tag as written,
         * where `take` is true. A tag is not followed, and a tag on a collection is refused still.
         */
        public function tags(bool $take): self
        {
        }

        /** The same options, reading a plain `<<` key as `keys` says. */
        public function mergeKeys(MergeKeys $keys): self
        {
        }

        /** The same options, {@see Edit} quoting a text for the readers `quoting` says. */
        public function quoting(Quoting $quoting): self
        {
        }
    }

    /** YAML read as the crate reads it. Its methods are static, and nothing makes one. */
    final class Yaml
    {
        private function __construct()
        {
        }

        /**
         * The one document `text` holds, read within `options`, or the reader's own.
         *
         * @throws YamlError {@see Reason::TooLarge} for a text longer than the options allow, before
         *                   anything is read; {@see Reason::Syntax} for one that is not YAML, or not
         *                   UTF-8, {@see Reason::Empty} for one that holds no document and
         *                   {@see Reason::Documents} at the second document of one that holds more;
         *                   and the reason of the first value or key it does not take, or that passes
         *                   a bound, each alias counted as the value it names
         */
        public static function read(#[SensitiveParameter] string $text, ?Options $options = null): Document
        {
        }

        /**
         * Every document `text` holds, in order: none for a text that is empty, or comments alone.
         *
         * @return list<Document>
         * @throws YamlError as {@see Yaml::read()}, but for `empty` and `documents`
         */
        public static function readAll(#[SensitiveParameter] string $text, ?Options $options = null): array
        {
        }
    }

    /**
     * A YAML file, read once and edited one edit after another, each made on the file as the ones
     * before it left it, with every other byte of it as it was, comments and blank lines among
     * them. A path is a list of steps, each a key of a mapping or, where the value is a sequence, an
     * index in decimal digits from 0. A refused edit leaves the file as it was. What the file says
     * is behind its methods, as a file may hold a credential, and only {@see Edit::read()} makes one.
     */
    final class Edit
    {
        private function __construct()
        {
        }

        /**
         * The YAML file `text`, read within `options`, or the reader's own, as {@see Yaml::read()}
         * reads it, and edited within them. A text that holds no document, such as one of comments
         * alone, is taken: a key {@see Edit::put()} into it makes its document.
         *
         * @throws YamlError whatever {@see Yaml::read()} refuses the text for, but `empty`
         */
        public static function read(#[SensitiveParameter] string $text, ?Options $options = null): Edit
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

        /** The document the file holds as it is, or `null` for a file that holds none. */
        public function document(): ?Document
        {
        }

        /**
         * The value at `path` of the document the file holds as it is, through aliases as through
         * any value, or `null` where the path names nothing.
         *
         * @param list<string> $path
         * @throws TypeError where a step is no string
         * @throws ValueError where a step is not UTF-8
         */
        public function get(#[SensitiveParameter] array $path): ?Node
        {
        }

        /**
         * Writes the scalar `path` names as `value`, in the style the old one was written in where
         * that style holds it, a block after `|` or `>` among them. A string is quoted where the
         * readers {@see Options::$quoting} names would read it as anything else. A sequence or a
         * mapping is a block below the key, or stands in brackets where the scalar does, and the
         * comment beside the scalar stays where it is.
         *
         * @param list<string> $path
         * @throws YamlError `empty` for a file that holds no document; `no_path` where a key or an
         *                   index on the path is not there, `mismatch` where it steps into a scalar
         *                   or names an item by what is no index, `not_scalar` where it names a
         *                   sequence or a mapping, and `shared` where it reaches its value through an
         *                   alias or an anchor; `long_key` where a key of `value` would be written in
         *                   more than 1024 characters, and `tag` where a tag in it is none, or the
         *                   options take no tags; the bounds over the text that would be written, and a
         *                   mapping of `value` with a key twice; and `layout` where that text says
         *                   anything else but the new value
         * @throws TypeError where a step is no string
         * @throws ValueError where a step or `value` is not UTF-8
         */
        public function set(
            #[SensitiveParameter]
            array $path,
            #[SensitiveParameter]
            bool|int|string|Tree|null $value,
        ): void {
        }

        /**
         * Writes the scalar `path` names as `value`, as {@see Edit::set()} writes it, and adds the
         * keys on the way that a block mapping does not have, each in a line of its own after the
         * mapping's last member. A file that holds no document is an empty mapping, and so is a null
         * the path steps into.
         *
         * @param list<string> $path
         * @throws YamlError as {@see Edit::set()}, but for a key that is not there, and for a file
         *                   that holds no document, which is refused only for the empty path; `flow`
         *                   where the key would be added to a flow mapping, `no_path` where an index
         *                   is not there, and `long_key` where a key added would be written in more
         *                   than 1024 characters, which a reader takes for no key on its line
         * @throws TypeError where a step is no string
         * @throws ValueError where a step or `value` is not UTF-8
         */
        public function put(
            #[SensitiveParameter]
            array $path,
            #[SensitiveParameter]
            bool|int|string|Tree|null $value,
        ): void {
        }

        /**
         * Writes `value` at `path` as {@see Edit::put()} does, but for where the first key it adds
         * goes: before the member at `index`, from 0, of the block mapping that lacks it, above the
         * comments right above that member. A key that is there is set where it stands.
         *
         * @param list<string> $path
         * @throws YamlError as {@see Edit::put()}, and `no_path` where `index` is past the mapping's
         *                   members
         * @throws TypeError where a step is no string
         * @throws ValueError where a step or `value` is not UTF-8, or `index` is below zero
         */
        public function putAt(
            #[SensitiveParameter]
            array $path,
            int $index,
            #[SensitiveParameter]
            bool|int|string|Tree|null $value,
        ): void {
        }

        /**
         * Adds `value` as an item after the last of the sequence at `path`: a line of its own at the
         * column of the others, or in the brackets they stand in. A null there is made a sequence of
         * the one item.
         *
         * @param list<string> $path
         * @throws YamlError as {@see Edit::set()}, but `mismatch` where `path` names no sequence and no
         *                   null, and `layout` where the item cannot be written there with every other
         *                   value as it is
         * @throws TypeError where a step is no string
         * @throws ValueError where a step or `value` is not UTF-8
         */
        public function push(
            #[SensitiveParameter]
            array $path,
            #[SensitiveParameter]
            bool|int|string|Tree|null $value,
        ): void {
        }

        /**
         * Adds `value` to the sequence at `path` as its item at `index`, from 0, before the one that
         * has it. A comment above that one stays above it, but in brackets, where the new item
         * stands right before it.
         *
         * @param list<string> $path
         * @throws YamlError as {@see Edit::push()}, and `no_path` where `index` is past the end
         * @throws TypeError where a step is no string
         * @throws ValueError where a step or `value` is not UTF-8, or `index` is below zero
         */
        public function insertAt(
            #[SensitiveParameter]
            array $path,
            int $index,
            #[SensitiveParameter]
            bool|int|string|Tree|null $value,
        ): void {
        }

        /**
         * Takes out the item at `index`, from 0, of the sequence at `path`, whatever it is. The
         * comments around it stay, and `[]` is left where it was the only one.
         *
         * @param list<string> $path
         * @throws YamlError as {@see Edit::insertAt()}, and `shared` where the item holds an anchor
         * @throws TypeError where a step is no string
         * @throws ValueError where a step is not UTF-8, or `index` is below zero
         */
        public function removeAt(#[SensitiveParameter] array $path, int $index): void
        {
        }
    }

    /**
     * A value an {@see Edit} writes that is more than `null`, a bool, an int or a string: a sequence
     * or a mapping of values, or a text with a tag. It may hold a credential, so a dump shows nothing
     * of it, and only its factories make one.
     */
    final class Tree
    {
        /** How many sequences and mappings deep a value is built. */
        public const int MOST_DEPTH = 256;

        private function __construct()
        {
        }

        /**
         * The sequence of `items`, in their order.
         *
         * @param list<bool|int|string|Tree|null> $items
         * @throws TypeError where an item is none of those
         * @throws ValueError where one is a string that is not UTF-8, or the sequence nests deeper than
         *                    {@see Tree::MOST_DEPTH}
         */
        public static function sequence(#[SensitiveParameter] array $items): Tree
        {
        }

        /**
         * The mapping of `entries`, each a list of a key and its value, in their order. An array of
         * PHP makes an int of a key that is a whole number, and holds no key twice, so the keys are
         * not its own.
         *
         * @param list<array{string, bool|int|string|Tree|null}> $entries
         * @throws TypeError where an entry is no such list
         * @throws ValueError as {@see Tree::sequence()}
         */
        public static function mapping(#[SensitiveParameter] array $entries): Tree
        {
        }

        /**
         * The text `text` with the tag `tag`, as it is written, with its `!`: `!secret` and
         * `db_password` are `!secret db_password`. An edit writes one only where its {@see Options}
         * take tags.
         */
        public static function tagged(string $tag, #[SensitiveParameter] string $text): Tree
        {
        }
    }

    /** One YAML document, read. Only the extension makes one. */
    final class Document implements Countable
    {
        private function __construct()
        {
        }

        /** The document's own value. */
        public function root(): Node
        {
        }

        /** How many values are written in the document: an alias writes none, nor does a key. */
        public function count(): int
        {
        }
    }

    /**
     * A value of a document, and where it starts. What it says is behind its methods. Only the
     * extension makes one.
     */
    final class Node
    {
        /**
         * The kind of the value.
         *
         * @var 'null'|'bool'|'integer'|'float'|'string'|'sequence'|'mapping'
         */
        public readonly string $kind;

        /**
         * Where the value starts, in bytes from the start of the text: at its anchor where it has
         * one, at its quote or its block mark. A value an alias names is where its anchor is.
         */
        public readonly int $at;

        /**
         * The tag the value is written with, as it is written, where the options take tags: only a
         * scalar has one, and it is then text.
         */
        public readonly ?string $tag;

        /** How a text value is written: plainly, in quotes or as a block. Null for any other value. */
        public readonly ?Style $style;

        private function __construct()
        {
        }

        /**
         * What the value is. A scalar written without quotes is what the core schema of YAML 1.2
         * says it is; one written in quotes or as a block is text.
         */
        public function value(): bool|int|float|string|Sequence|Mapping|null
        {
        }

        /**
         * Where the value's own text starts in `text`, the text the document was read from: past its
         * anchor, its tag and what stands between them and it. Any value but text is at `$at`.
         */
        public function textAt(#[SensitiveParameter] string $text): int
        {
        }

        /** Whether the value is a null. */
        public function isNull(): bool
        {
        }

        /** The boolean, where the value is one. */
        public function asBool(): ?bool
        {
        }

        /** The integer, where the value is one: a float is none, whatever it says. */
        public function asInt(): ?int
        {
        }

        /** The float, where the value is one: an integer is none. */
        public function asFloat(): ?float
        {
        }

        /** The text, where the value is text: a number or a boolean is none. */
        public function asString(): ?string
        {
        }

        /** The value of the key `name`, where this is a mapping that has it. */
        public function get(#[SensitiveParameter] string $name): ?Node
        {
        }

        /** The item at `index`, from 0, where this is a sequence that has it. */
        public function item(int $index): ?Node
        {
        }
    }

    /** The items of a sequence, in the order they are written. Only the extension makes one. */
    final class Sequence implements Countable
    {
        private function __construct()
        {
        }

        /** How many items it has. */
        public function count(): int
        {
        }

        /** The item at `index`, from 0, where it has one. */
        public function get(int $index): ?Node
        {
        }

        /**
         * Every item, in the order they are written.
         *
         * @return list<Node>
         */
        public function items(): array
        {
        }
    }

    /**
     * The members of a mapping, each a key and its value, in the order they are written. No mapping
     * has a key twice. Only the extension makes one.
     */
    final class Mapping implements Countable
    {
        private function __construct()
        {
        }

        /** How many members it has. */
        public function count(): int
        {
        }

        /** The value of the key `name`, found by halving the keys, however many the mapping has. */
        public function get(#[SensitiveParameter] string $name): ?Node
        {
        }

        /**
         * Every member, in the order they are written: its key and its value.
         *
         * @return list<array{Key, Node}>
         */
        public function members(): array
        {
        }
    }

    /**
     * A key of a mapping: text, what its scalar says, however it is written. What it says is behind
     * {@see Key::name()}. Only the extension makes one.
     */
    final class Key
    {
        /** Where the key starts, in bytes from the start of the text. */
        public readonly int $at;

        private function __construct()
        {
        }

        /** What the key says. */
        public function name(): string
        {
        }
    }
}
