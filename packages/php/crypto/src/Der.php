<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use SensitiveParameter;

/**
 * DER, the encoding keys and certificates travel in, read one element at a time as
 * `lunarlight-crypto` reads it.
 *
 * A reader asks for each element in the order its structure has them, so nothing here recurses: a
 * structure inside another is read by a reader of its own, over its content. Every length is
 * checked against the bytes that are left before anything is taken, so no input reads past its end,
 * however it is written. DER gives each value one spelling, and only that one is read: a tag number
 * in its shortest form, a definite length in its shortest form, and an `INTEGER` with no byte it
 * does not need. A tag number may take more than one byte, up to {@see Der::MOST_TAG_NUMBER}. What
 * is not read is left where it was, and the caller says what that means.
 *
 * A tag is one integer, so that two tags are the same where they are equal: its class and form
 * above 2^28 and its own number below, as {@see Der::tag()} makes it.
 */
final class Der
{
    /**
     * The largest tag number that is read: 2^28 - 1, the most four bytes of a tag's number hold.
     * No structure numbers its fields past a few thousand, and a longer number is refused before it
     * is read.
     */
    public const int MOST_TAG_NUMBER = (1 << 28) - 1;

    /** What a tag's class and form are worth: they are the bits above its own number. */
    private const int FORM = 1 << 28;

    public const int BOOLEAN = 1;
    public const int INTEGER = 2;
    public const int BIT_STRING = 3;
    public const int OCTET_STRING = 4;
    public const int NULL = 5;
    public const int OID = 6;
    public const int ENUMERATED = 10;
    public const int UTF8_STRING = 12;
    public const int SEQUENCE = self::FORM + 16;
    public const int SET = self::FORM + 17;
    public const int PRINTABLE_STRING = 19;
    public const int IA5_STRING = 22;
    public const int UTC_TIME = 23;
    public const int GENERALIZED_TIME = 24;

    /**
     * `[0]` around a structure: the attributes of a PKCS#8 key, and the parameters of an EC private
     * key.
     */
    public const int CONTEXT_0 = 5 * self::FORM;

    /** `[1]` around a structure: the public key of an EC private key, and the one some writers give a PKCS#8 key's. */
    public const int CONTEXT_1 = 5 * self::FORM + 1;

    /** `[1]` in place of a `BIT STRING`: the public key of a PKCS#8 key as RFC 5958 writes it. */
    public const int IMPLICIT_1 = 4 * self::FORM + 1;

    /** @internal */
    public const string RSA_ENCRYPTION = "\x2A\x86\x48\x86\xF7\x0D\x01\x01\x01";
    /** @internal */
    public const string EC_PUBLIC_KEY = "\x2A\x86\x48\xCE\x3D\x02\x01";
    /** @internal */
    public const string P256 = "\x2A\x86\x48\xCE\x3D\x03\x01\x07";
    /** @internal */
    public const string P384 = "\x2B\x81\x04\x00\x22";
    /** @internal */
    public const string ED25519 = "\x2B\x65\x70";
    /** @internal The contents of `id-ml-dsa-44`, `-65` and `-87` (RFC 9881). */
    public const string ML_DSA_44 = "\x60\x86\x48\x01\x65\x03\x04\x03\x11";
    /** @internal */
    public const string ML_DSA_65 = "\x60\x86\x48\x01\x65\x03\x04\x03\x12";
    /** @internal */
    public const string ML_DSA_87 = "\x60\x86\x48\x01\x65\x03\x04\x03\x13";

    /** The classes, in the order of the two high bits of a tag's first byte. */
    private const array CLASSES = [TagClass::Universal, TagClass::Application, TagClass::Context, TagClass::Private];

    /**
     * The most bytes a long-form length is written in. Four say up to 4 GiB, far beyond any key,
     * and a longer one is refused before it is read.
     */
    private const int LENGTH_BYTES = 4;

    public function __construct(#[SensitiveParameter] private string $rest) {}

    /**
     * The tag of class `class` and number `number`, constructed of other elements where
     * `constructed` says so.
     */
    public static function tag(TagClass $class, bool $constructed, int $number): int
    {
        $index = (int) array_search($class, self::CLASSES, true);

        return ($index * 2 + ($constructed ? 1 : 0)) * self::FORM + $number;
    }

    /** The context tag `[number]` around another element, as an `EXPLICIT` field is written. */
    public static function explicit(int $number): int
    {
        return self::tag(TagClass::Context, true, $number);
    }

    /** The context tag `[number]` in place of a primitive element's own, as an `IMPLICIT` field is written. */
    public static function implicit(int $number): int
    {
        return self::tag(TagClass::Context, false, $number);
    }

    /** The class of the tag `tag`. */
    public static function tagClass(int $tag): TagClass
    {
        return self::CLASSES[intdiv($tag, 2 * self::FORM) & 3];
    }

    /** Whether an element of the tag `tag` is constructed of other elements. */
    public static function tagConstructed(int $tag): bool
    {
        return (intdiv($tag, self::FORM) & 1) === 1;
    }

    /** The number of the tag `tag` in its class. */
    public static function tagNumber(int $tag): int
    {
        return $tag % self::FORM;
    }

    /**
     * The tag the bytes left start with and the bytes it takes, where it is written in its shortest
     * form: a number below 31 in the first byte, and a larger one in base 128 after it, in at most
     * four bytes and with no leading group of zero.
     *
     * @return ?array{int, int}
     */
    private function head(): ?array
    {
        if ($this->rest === '') {
            return null;
        }
        $first = \ord($this->rest[0]);
        $form = ($first >> 6) * 2 + ($first >> 5 & 1);
        if (($first & 0x1F) !== 0x1F) {
            return [$form * self::FORM + ($first & 0x1F), 1];
        }
        $number = 0;
        for ($at = 1; $at <= 4; ++$at) {
            if ($at >= \strlen($this->rest)) {
                return null;
            }
            $byte = \ord($this->rest[$at]);
            if ($at === 1 && $byte === 0x80) {
                return null;
            }
            $number = $number << 7 | ($byte & 0x7F);
            if ($byte < 0x80) {
                return $number >= 0x1F ? [$form * self::FORM + $number, $at + 1] : null;
            }
        }

        return null;
    }

    /** The tag of the next element, without reading it, where it can be read. */
    public function peek(): ?int
    {
        return $this->head()[0] ?? null;
    }

    /**
     * The next element, whatever its tag. A tag number in more bytes than it needs or past
     * {@see Der::MOST_TAG_NUMBER}, an indefinite length, a length that is not in its shortest form
     * or is longer than the bytes that are left, are each refused, and nothing is taken.
     *
     * @phpstan-impure
     */
    public function any(): ?DerElement
    {
        $head = $this->head();
        if ($head === null || \strlen($this->rest) <= $head[1]) {
            return null;
        }
        [$tag, $start] = $head;
        $length = \ord($this->rest[$start]);
        ++$start;
        if ($length >= 0x80) {
            // An indefinite length has no bytes, and comes to less than a long form is for; one
            // cut short by the end leaves fewer bytes than it says. Each is refused as those are.
            $count = $length & 0x7F;
            $bytes = substr($this->rest, $start, $count);
            if ($count > self::LENGTH_BYTES || str_starts_with($bytes, "\0")) {
                return null;
            }
            $length = array_reduce(
                str_split($bytes),
                static fn(int $sum, string $byte): int => $sum << 8 | \ord($byte),
                0,
            );
            if ($length < 0x80) {
                return null;
            }
            $start += $count;
        }
        if (\strlen($this->rest) - $start < $length) {
            return null;
        }
        $element = new DerElement(
            $tag,
            substr($this->rest, $start, $length),
            substr($this->rest, 0, $start + $length),
        );
        $this->rest = substr($this->rest, $start + $length);

        return $element;
    }

    /**
     * The content of the next element, which must have the tag `tag`.
     *
     * @phpstan-impure
     */
    public function element(int $tag): ?string
    {
        $before = $this->rest;
        $found = $this->any();
        if ($found === null || $found->tag !== $tag) {
            $this->rest = $before;

            return null;
        }

        return $found->content;
    }

    /**
     * The content of the next element where it has the tag `tag`, and nothing where another
     * element or none follows.
     *
     * An element of that tag that cannot be read is left where it is, so the structure it is in
     * does not end where it must, and is refused there rather than taken for one without it.
     *
     * @phpstan-impure
     */
    public function optional(int $tag): ?string
    {
        return $this->peek() === $tag ? $this->element($tag) : null;
    }

    /**
     * The unsigned big-endian value of the next `INTEGER`, without the zero byte that keeps it
     * positive. A negative integer, and one with more leading bytes than it needs, are refused.
     *
     * @phpstan-impure
     */
    public function unsigned(): ?string
    {
        $before = $this->rest;
        $value = self::unsignedOf($this->element(self::INTEGER));
        if ($value === null) {
            $this->rest = $before;
        }

        return $value;
    }

    /**
     * The unsigned big-endian value of an `INTEGER`'s content, without the zero byte that keeps it
     * positive. A negative integer, and one with more leading bytes than it needs, are refused.
     */
    public static function unsignedOf(#[SensitiveParameter] ?string $content): ?string
    {
        if ($content === null || $content === '' || \ord($content[0]) >= 0x80) {
            return null;
        }
        if ($content[0] !== "\0") {
            return $content;
        }

        return \strlen($content) > 1 && \ord($content[1]) < 0x80 ? null : substr($content, 1);
    }

    /**
     * The small integer the next `INTEGER` holds: the version of a key's structure.
     *
     * @phpstan-impure
     */
    public function version(): ?int
    {
        $before = $this->rest;
        $content = $this->element(self::INTEGER);
        if ($content !== null && \strlen($content) === 1 && \ord($content) < 0x80) {
            return \ord($content);
        }
        $this->rest = $before;

        return null;
    }

    /** The bytes that have not been read. */
    public function rest(): string
    {
        return $this->rest;
    }

    /** Whether every byte has been read: the end of a structure that must not be followed by anything. */
    public function empty(): bool
    {
        return $this->rest === '';
    }

    /** The content of the one element of tag `tag` that is the whole of `der`. */
    public static function whole(#[SensitiveParameter] string $der, int $tag): ?string
    {
        $reader = new self($der);
        $content = $reader->element($tag);

        return $reader->empty() ? $content : null;
    }

    /** The content of a `BIT STRING` that has no unused bits, which is how a key is written into one. */
    public static function bits(#[SensitiveParameter] ?string $content): ?string
    {
        return $content !== null && str_starts_with($content, "\0") ? substr($content, 1) : null;
    }

    /** The bytes the tag `tag` is written as, in its shortest form. */
    private static function identifier(int $tag): string
    {
        $number = self::tagNumber($tag);
        $first = (intdiv($tag, 2 * self::FORM) & 3) << 6 | (self::tagConstructed($tag) ? 0x20 : 0);
        if ($number < 0x1F) {
            return \chr($first | $number);
        }
        $groups = \chr($number & 0x7F);
        for ($left = $number >> 7; $left > 0; $left >>= 7) {
            $groups = \chr(0x80 | $left & 0x7F) . $groups;
        }

        return \chr($first | 0x1F) . $groups;
    }

    /** The tag and the length that open a DER element of `length` bytes of content, in their shortest form. */
    private static function header(int $tag, int $length): string
    {
        if ($length < 0x80) {
            return self::identifier($tag) . \chr($length);
        }
        $bytes = ltrim(pack('J', $length), "\0");

        return self::identifier($tag) . \chr(0x80 | \strlen($bytes)) . $bytes;
    }

    /**
     * One DER element of tag `tag` whose content is `content`.
     *
     * @internal
     */
    public static function write(int $tag, #[SensitiveParameter] string $content): string
    {
        return self::header($tag, \strlen($content)) . $content;
    }

    /**
     * The unsigned big-endian `value` as one DER `INTEGER`: its leading zeros taken off, and one
     * put back where the first bit would make it negative.
     *
     * @internal
     */
    public static function integer(#[SensitiveParameter] string $value): string
    {
        $trimmed = ltrim($value, "\0");

        return $trimmed !== '' && \ord($trimmed[0]) < 0x80
            ? self::write(self::INTEGER, $trimmed)
            : self::write(self::INTEGER, "\0" . $trimmed);
    }

    /**
     * The object identifier whose content is `content`, as DER.
     *
     * @internal
     */
    public static function oid(#[SensitiveParameter] string $content): string
    {
        return self::write(self::OID, $content);
    }
}
