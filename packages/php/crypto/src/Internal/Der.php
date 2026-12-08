<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Internal;

use SensitiveParameter;

/**
 * The DER that keys travel in, read and written as `lunarlight-crypto` reads and writes it.
 *
 * Only what the key structures need is read: one-byte tags, definite lengths in their shortest
 * form, and unsigned integers. A key reader asks for each element in the order its structure has
 * them, so nothing here recurses, and a length is checked against the bytes that are left before
 * anything is taken: no input reads past its end, however it is written.
 *
 * @internal
 */
final class Der
{
    public const int INTEGER = 0x02;
    public const int BIT_STRING = 0x03;
    public const int OCTET_STRING = 0x04;
    public const int NULL = 0x05;
    public const int OID = 0x06;
    public const int SEQUENCE = 0x30;

    /** `[0]` around a structure: the attributes of a PKCS#8 key, and the parameters of an EC private key. */
    public const int CONTEXT_0 = 0xA0;

    /** `[1]` around a structure: the public key of an EC private key, and the one some writers give a PKCS#8 key's. */
    public const int CONTEXT_1 = 0xA1;

    /** `[1]` in place of a `BIT STRING`: the public key of a PKCS#8 key as RFC 5958 writes it. */
    public const int IMPLICIT_1 = 0x81;

    public const string RSA_ENCRYPTION = "\x2A\x86\x48\x86\xF7\x0D\x01\x01\x01";
    public const string EC_PUBLIC_KEY = "\x2A\x86\x48\xCE\x3D\x02\x01";
    public const string P256 = "\x2A\x86\x48\xCE\x3D\x03\x01\x07";
    public const string P384 = "\x2B\x81\x04\x00\x22";
    public const string ED25519 = "\x2B\x65\x70";

    /**
     * The most bytes a long-form length is written in. Four say up to 4 GiB, far beyond any key,
     * and a longer one is refused before it is read.
     */
    private const int LENGTH_BYTES = 4;

    public function __construct(#[SensitiveParameter] private string $rest) {}

    /** The tag of the next element, without reading it. */
    private function peek(): ?int
    {
        return $this->rest === '' ? null : \ord($this->rest[0]);
    }

    /**
     * The tag and the content of the next element.
     *
     * The tag is its first byte. One whose number takes more, which DER writes for a number past
     * 30, is never the tag of an element a key has, and is refused as any other it is not asked
     * for. An indefinite length, and a length that is not in its shortest form, are refused, as
     * DER refuses them: each is a second spelling of the same key.
     *
     * @return ?array{int, string}
     *
     * @phpstan-impure
     */
    private function any(): ?array
    {
        if (\strlen($this->rest) < 2) {
            return null;
        }
        $tag = \ord($this->rest[0]);
        $length = \ord($this->rest[1]);
        $start = 2;
        if ($length >= 0x80) {
            // An indefinite length has no bytes, and comes to less than a long form is for; one
            // cut short by the end leaves fewer bytes than it says. Each is refused as those are.
            $count = $length & 0x7F;
            $bytes = substr($this->rest, 2, $count);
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
        $content = substr($this->rest, $start, $length);
        $this->rest = substr($this->rest, $start + $length);

        return [$tag, $content];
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
        if ($found === null || $found[0] !== $tag) {
            $this->rest = $before;

            return null;
        }

        return $found[1];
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
        $content = $this->element(self::INTEGER);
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
        $content = $this->element(self::INTEGER);

        return $content !== null && \strlen($content) === 1 && \ord($content) < 0x80 ? \ord($content) : null;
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

    /** The tag and the length that open a DER element of `length` bytes of content, in their shortest form. */
    private static function header(int $tag, int $length): string
    {
        if ($length < 0x80) {
            return \chr($tag) . \chr($length);
        }
        $bytes = ltrim(pack('J', $length), "\0");

        return \chr($tag) . \chr(0x80 | \strlen($bytes)) . $bytes;
    }

    /** One DER element of tag `tag` whose content is `content`. */
    public static function write(int $tag, #[SensitiveParameter] string $content): string
    {
        return self::header($tag, \strlen($content)) . $content;
    }

    /**
     * The unsigned big-endian `value` as one DER `INTEGER`: its leading zeros taken off, and one
     * put back where the first bit would make it negative.
     */
    public static function integer(#[SensitiveParameter] string $value): string
    {
        $trimmed = ltrim($value, "\0");

        return $trimmed !== '' && \ord($trimmed[0]) < 0x80
            ? self::write(self::INTEGER, $trimmed)
            : self::write(self::INTEGER, "\0" . $trimmed);
    }

    /** The object identifier whose content is `content`, as DER. */
    public static function oid(#[SensitiveParameter] string $content): string
    {
        return self::write(self::OID, $content);
    }
}
