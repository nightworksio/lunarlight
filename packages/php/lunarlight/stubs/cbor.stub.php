<?php

// The classes ext-lunarlight registers for `cbor`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Cbor\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Cbor {
    use Countable;
    use InvalidArgumentException;
    use Lunarlight\Problem\Refusal;
    use SensitiveParameter;
    use Stringable;
    use ValueError;

    /** Why bytes are not one CBOR item in deterministic form, by the name it has in every language. */
    enum Reason: string
    {
        case TooLong = 'too_long';
        case Truncated = 'truncated';
        case Reserved = 'reserved';
        case Indefinite = 'indefinite';
        case NotMinimal = 'not_minimal';
        case Tag = 'tag';
        case Float = 'float';
        case Simple = 'simple';
        case Utf8 = 'utf8';
        case Depth = 'depth';
        case Items = 'items';
        case Unsorted = 'unsorted';
        case DuplicateKey = 'duplicate_key';
        case Trailing = 'trailing';

        /** What the reason means, as a sentence without its end. */
        public function says(): string
        {
        }
    }

    /** What an item is. */
    enum Shape
    {
        case Integer;
        case Bytes;
        case Text;
        case Array;
        case Map;
        case Bool;
        case Null;
    }

    /**
     * Why bytes are not one CBOR item in deterministic form, and the byte, counted from 0, the
     * fault is at. It holds nothing of the bytes, so it may be printed wherever they may not. Only
     * the extension makes one.
     */
    final class CborError extends InvalidArgumentException implements Refusal
    {
        /** Why the bytes were refused. */
        public readonly Reason $reason;

        /**
         * The byte the fault is at: the first of the item at fault, or, for bytes that end inside
         * an item's items, where the next was to begin, and for {@see Reason::Trailing} the first
         * after the item. Bytes refused before they are read, {@see Reason::TooLong}, name none.
         */
        public readonly ?int $at;

        /**
         * The limit the bytes passed, for a reason that is one: in bytes, in levels of maps and
         * arrays, or in items.
         */
        public readonly ?int $most;

        private function __construct()
        {
        }

        /** Why the bytes were refused. */
        public function reason(): Reason
        {
        }

        /** Its reason's name, in `snake_case`, the same in every language. */
        public function kind(): string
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
     * How much CBOR is read: its bytes, how deep its maps and arrays nest, and how many items it
     * holds. Each grows with the bytes in its own way, so each has a bound of its own.
     */
    final class Limits
    {
        /** 64 KiB of bytes. */
        public const int MOST_BYTES = 64 * 1024;

        /** 16 levels of maps and arrays, four times the four CTAP2 lets an authenticator write. */
        public const int MOST_DEPTH = 16;

        /** 4096 items, each key and each value of a map one. */
        public const int MOST_ITEMS = 4096;

        /** @throws ValueError where a bound is below zero */
        public function __construct(?int $bytes = null, ?int $depth = null, ?int $items = null)
        {
        }

        /**
         * The same limits, reading at most `bytes` bytes.
         *
         * @throws ValueError where it is below zero
         */
        public function bytes(int $bytes): self
        {
        }

        /**
         * The same limits, reading maps and arrays at most `depth` levels deep: the outermost is
         * the first level, and an item that is neither nests nothing.
         *
         * @throws ValueError where it is below zero
         */
        public function depth(int $depth): self
        {
        }

        /**
         * The same limits, reading at most `items` items, the outermost among them, and each key
         * and each value of a map one.
         *
         * @throws ValueError where it is below zero
         */
        public function items(int $items): self
        {
        }

        /** The most bytes read. */
        public function mostBytes(): int
        {
        }

        /** The deepest maps and arrays are read. */
        public function mostDepth(): int
        {
        }

        /** The most items read. */
        public function mostItems(): int
        {
        }
    }

    /** One CBOR item, read in deterministic form within {@see Limits}. */
    final class Document
    {
        /**
         * The one item `bytes` hold, with nothing after it.
         *
         * @throws CborError why the bytes are not one item in deterministic form within `limits`
         */
        public static function read(#[SensitiveParameter] string $bytes, ?Limits $limits = null): self
        {
        }

        /**
         * The item `bytes` begin with, whatever follows it, which {@see Document::length()} says
         * where it begins. `limits` bounds all of `bytes`.
         *
         * @throws CborError why the bytes do not begin with an item in deterministic form
         */
        public static function readPrefix(#[SensitiveParameter] string $bytes, ?Limits $limits = null): self
        {
        }

        /** The outermost item. */
        public function root(): Item
        {
        }

        /** How many bytes the item is written in, from the first. */
        public function length(): int
        {
        }
    }

    /** One item of a {@see Document}: the outermost, or one a map or an array holds. */
    final class Item
    {
        /** What it is. */
        public function shape(): Shape
        {
        }

        /** The bytes it is written in, head and all it holds, as they were handed over. */
        public function raw(): string
        {
        }

        /** The integer it is, where it is one. */
        public function integer(): ?Integer
        {
        }

        /** The bytes it is, where it is a string of bytes. */
        public function bytes(): ?string
        {
        }

        /** The text it is, where it is one. */
        public function text(): ?string
        {
        }

        /**
         * The items it holds, in order, where it is an array.
         *
         * @return ?list<Item>
         */
        public function array(): ?array
        {
        }

        /** Its keys and their values, where it is a map. */
        public function map(): ?Entries
        {
        }

        /** The boolean it is, where it is `false` or `true`. */
        public function boolean(): ?bool
        {
        }

        /** Whether it is `null`. */
        public function isNull(): bool
        {
        }
    }

    /**
     * The entries of a map, each key with its value, the keys in the order they are written in,
     * which is the order of their bytes. No key is written twice, so a key looked up has one value
     * at most.
     */
    final class Entries implements Countable
    {
        /**
         * Each key with its value, in order.
         *
         * @return list<array{Item, Item}>
         */
        public function pairs(): array
        {
        }

        /** How many keys the map has. */
        public function count(): int
        {
        }

        /** The value of the key that is the integer `key`, where the map has one. */
        public function integer(int $key): ?Item
        {
        }

        /** The value of the key that is the text `key`, where the map has one. */
        public function text(#[SensitiveParameter] string $key): ?Item
        {
        }
    }

    /**
     * A CBOR integer: from −2⁶⁴ to 2⁶⁴ − 1, which no PHP integer holds all of. It is written in
     * decimal, with a `-` before one below zero.
     */
    final class Integer implements Stringable
    {
        /** Whether it is below zero. */
        public function isNegative(): bool
        {
        }

        /** The integer, where a PHP integer holds it, as every label and algorithm of COSE is held. */
        public function toInt(): ?int
        {
        }

        public function __toString(): string
        {
        }
    }
}
