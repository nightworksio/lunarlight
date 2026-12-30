<?php

// The classes ext-lunarlight registers for `http`, under `Lunarlight\Http\`, as PHP declares them,
// for an analysis and for an editor: structured fields, as RFC 9651 writes them. The stubs of
// `http` are a file for each part of it, `http-<part>.stub.php`. A plain value is a `readonly`
// property, which the extension serves by a getter; what may hold a credential is behind a method,
// and hands it over as a `Secret` or a `SecretText`. It is never loaded: the extension defines
// these classes. The extension's `tests/StubTest.php` holds each class, property and method here to
// the extension's own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use InvalidArgumentException;
    use Lunarlight\Problem;
    use SensitiveParameter;

    /**
     * The readers of a structured field. A text that is not wholly what is asked for is refused
     * whole, with the byte where reading stopped.
     */
    final class Structured
    {
        /** The most an integer is, either side of zero. */
        public const int MOST_INTEGER = 999999999999999;

        private function __construct()
        {
        }

        /**
         * `field` read as a dictionary: each member an `Item` or an `InnerList` by its key, in the
         * order its key was first written.
         *
         * @return array<string, Item|InnerList>
         * @throws StructuredError with the byte where reading stopped
         */
        public static function dictionary(#[SensitiveParameter] string $field): array
        {
        }

        /**
         * `field` read as a list: each member an `Item` or an `InnerList`, in order.
         *
         * @return list<Item|InnerList>
         */
        public static function list(#[SensitiveParameter] string $field): array
        {
        }

        /** `field` read as one item. */
        public static function item(#[SensitiveParameter] string $field): Item
        {
        }
    }

    /** An item: a bare item and its parameters. Only the extension makes one. */
    final class Item
    {
        /** The bare item. */
        public readonly Bare $bare;

        /**
         * Its parameters, each bare item by its key, in order.
         *
         * @var array<string, Bare>
         */
        public readonly array $parameters;

        private function __construct()
        {
        }
    }

    /** An inner list: its items and its own parameters. Only the extension makes one. */
    final class InnerList
    {
        /**
         * Its items, in order.
         *
         * @var list<Item>
         */
        public readonly array $items;

        /**
         * Its parameters, each bare item by its key, in order.
         *
         * @var array<string, Bare>
         */
        public readonly array $parameters;

        private function __construct()
        {
        }
    }

    /**
     * A bare item: a value without its parameters, of one of RFC 9651's kinds. A dump shows its
     * kind alone, as a byte sequence may be a signature. Only the extension makes one.
     */
    final class Bare
    {
        /**
         * Its kind, as RFC 9651 names it: `integer`, `decimal`, `string`, `token`, `bytes`,
         * `boolean`, `date` or `display`.
         */
        public readonly string $kind;

        private function __construct()
        {
        }

        /**
         * Its value: an integer as an `int`, a decimal as a `float`, a string, a token and a
         * display string as text, a byte sequence as its bytes, a boolean as a `bool`, and a date
         * as its seconds since 1970.
         */
        public function value(): int|float|string|bool
        {
        }

        /** A decimal's value in thousandths, exactly, or `null` for any other kind. */
        public function thousandths(): ?int
        {
        }

        /**
         * What a dump shows of it: its kind.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /** Why a structured field is not read or written. */
    enum StructuredFault: string
    {
        /** The text is not in RFC 9651's grammar. */
        case Malformed = 'malformed';

        /** The value is one RFC 9651 cannot write. */
        case Unwritable = 'unwritable';
    }

    /**
     * A structured field that is not read, and the byte where reading stopped, or a value that is
     * not written. It never quotes the field.
     */
    final class StructuredError extends InvalidArgumentException implements Problem\Explain, Problem\Refusal
    {
        /** What is wrong. */
        public readonly StructuredFault $reason;

        /** The byte where reading stopped, or `null` for a value that is not written. */
        public readonly ?int $at;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): StructuredFault
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        public function explain(Problem\Code $code): Problem\Problem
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
}
