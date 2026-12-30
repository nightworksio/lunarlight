<?php

// The classes ext-lunarlight registers for `crypto`, under `Lunarlight\Crypto\`, as PHP declares
// them, for an analysis and for an editor: its DER reader and writers and its PEM armour. The
// stubs of `crypto` are a file for each part of it, `crypto-<part>.stub.php`. A plain value is a
// `readonly` property, which the extension serves by a getter. It is never loaded: the extension
// defines these classes. The extension's `tests/StubTest.php` holds each class, property and
// method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Crypto {
    use InvalidArgumentException;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use SensitiveParameter;
    use ValueError;

    /** The class of a tag: whose numbering its number is in, by the name it has in every language. */
    enum TagClass: string
    {
        /** ASN.1's own types: `INTEGER`, `SEQUENCE` and the rest. */
        case Universal = 'universal';

        /** A type an application defines. */
        case Application = 'application';

        /** A field of the structure it is in, by its number there: `[0]`. */
        case Context = 'context';

        /** A type an organisation defines, for its private use. */
        case PrivateUse = 'private';
    }

    /** The tag of an element of DER: its class, whether it is constructed of other elements, and its number. */
    final class Tag
    {
        /** The largest tag number that is read and written: 2^28 - 1. */
        public const int MOST_TAG_NUMBER = 268435455;

        /** The tag's class. */
        public readonly TagClass $class;

        /** Whether the element is constructed of other elements. */
        public readonly bool $constructed;

        /** The tag's number in its class. */
        public readonly int $number;

        /**
         * The tag of class `class` and number `number`, constructed where `constructed` says so.
         *
         * @throws ValueError where `number` is below zero or past {@see Tag::MOST_TAG_NUMBER}
         */
        public function __construct(TagClass $class, bool $constructed, int $number)
        {
        }

        /**
         * The tag a one-byte identifier is, such as `0x30` for a `SEQUENCE`; null where the five low
         * bits are all set, as that byte opens a longer tag, or where `byte` is no byte.
         */
        public static function fromByte(int $byte): ?self
        {
        }

        /**
         * The context tag `[number]` around another element, as an `EXPLICIT` field is written.
         *
         * @throws ValueError where `number` is below zero or past {@see Tag::MOST_TAG_NUMBER}
         */
        public static function explicit(int $number): self
        {
        }

        /**
         * The context tag `[number]` in place of a primitive element's own, as an `IMPLICIT` field is
         * written.
         *
         * @throws ValueError where `number` is below zero or past {@see Tag::MOST_TAG_NUMBER}
         */
        public static function implicit(int $number): self
        {
        }

        /** Whether `other` is the same tag. */
        public function equals(Tag $other): bool
        {
        }

        /** @return array{class: string, constructed: bool, number: int} */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * One element of DER that was read. Its content may be a private key's, so a dump shows its tag
     * and the length of its content alone. Only the extension makes one.
     */
    final class DerElement
    {
        /** The element's tag. */
        public readonly Tag $tag;

        private function __construct()
        {
        }

        /** The element's content, without its tag and its length. */
        public function content(): string
        {
        }

        /** The element as it is written, tag and length and content, which a signature covers. */
        public function encoded(): string
        {
        }

        /** @return array{tag: Tag, length: int} */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * A cursor over DER, which hands out one element at a time in DER's one spelling of each. Each
     * method answers null where the next element is not what it asks for, and takes nothing then.
     * The DER may be a private key's, so no trace shows it and a dump shows none of it.
     */
    final class DerReader
    {
        /** A reader at the start of `der`. */
        public function __construct(#[SensitiveParameter] string $der)
        {
        }

        /** The tag of the next element, without reading it, where it can be read. */
        public function peek(): ?Tag
        {
        }

        /** The next element, whatever its tag. */
        public function any(): ?DerElement
        {
        }

        /** The content of the next element, which must have the tag `tag`. */
        public function element(Tag $tag): ?string
        {
        }

        /** The content of the next element where it has the tag `tag`, and null where it has another. */
        public function optional(Tag $tag): ?string
        {
        }

        /** The unsigned big-endian value of the next `INTEGER`, without the zero that keeps it positive. */
        public function unsigned(): ?string
        {
        }

        /** The bytes that have not been read. */
        public function rest(): string
        {
        }

        /** Whether every byte has been read. */
        public function isEmpty(): bool
        {
        }
    }

    /**
     * What reads an element of DER whole and what writes one. What each is handed may be a private
     * key's, so no trace shows it. Only its static methods are called.
     */
    final class Der
    {
        private function __construct()
        {
        }

        /** The content of the one element of tag `tag` that is the whole of `der`, or null. */
        public static function whole(#[SensitiveParameter] string $der, Tag $tag): ?string
        {
        }

        /** The unsigned value of an `INTEGER`'s content, or null for a negative or overlong one. */
        public static function unsigned(#[SensitiveParameter] string $content): ?string
        {
        }

        /** The content of a `BIT STRING` that has no unused bits, or null where it has some. */
        public static function bits(#[SensitiveParameter] string $content): ?string
        {
        }

        /**
         * The tag and the length that open an element of `length` bytes of content.
         *
         * @throws ValueError where `length` is below zero
         */
        public static function header(Tag $tag, int $length): string
        {
        }

        /** One element of tag `tag` whose content is `parts` one after the other. */
        public static function write(Tag $tag, #[SensitiveParameter] string ...$parts): string
        {
        }

        /** The unsigned big-endian `value` as one `INTEGER`, in its one spelling. */
        public static function integer(#[SensitiveParameter] string $value): string
        {
        }
    }

    /**
     * One PEM block that was read (RFC 7468): its label and the DER it holds. A block whose label
     * names a private key is refused both ways; {@see Pem::armourPrivate()} writes one from a
     * secret into another. Only the extension makes one.
     */
    final class Pem
    {
        /** The label, as the `BEGIN` and `END` lines write it. */
        public readonly string $label;

        /** The DER the block holds. */
        public readonly string $der;

        private function __construct()
        {
        }

        /**
         * The block of `der` labelled `label`, in lines of 64 characters, each ending with `\n`.
         *
         * @throws PemError of {@see PemReason::Label} or {@see PemReason::PrivateKey}
         */
        public static function armour(string $label, #[SensitiveParameter] string $der): string
        {
        }

        /**
         * The one block that is the whole of `text`, with nothing around it but whitespace.
         *
         * @throws PemError
         */
        public static function unarmour(#[SensitiveParameter] string $text): self
        {
        }

        /** The `PRIVATE KEY` block of the PKCS#8 key `der` holds, in a secret of the same name. */
        public static function armourPrivate(#[SensitiveParameter] Secret $der): Secret
        {
        }
    }

    /** Why a PEM block is not read or written, by the name each has in every language. */
    enum PemReason: string
    {
        /** The text is not one PEM block with nothing but whitespace around it, or not base64. */
        case Armour = 'armour';

        /** The label is not one RFC 7468 allows. */
        case Label = 'label';

        /** The label names a private key, which {@see PrivateKey} reads and writes. */
        case PrivateKey = 'private';
    }

    /**
     * A PEM block that is not read or written: why. It holds nothing of the block, so it may be
     * printed. Only the extension makes one. Where the extension carries `problem`, it explains
     * itself as the problem its reader sees.
     */
    final class PemError extends InvalidArgumentException implements Explain, Refusal
    {
        /** Why the block is not read or written. */
        public readonly PemReason $reason;

        private function __construct()
        {
        }

        /** Why the block is not read or written. */
        public function reason(): PemReason
        {
        }

        /** Why, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /** This refusal, explained as the problem `code`, with its message as the detail. */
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
}
