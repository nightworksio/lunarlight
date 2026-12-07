<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

use Lunarlight\Bytes\Text;
use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * The DER and the PEM armour keys travel in, read as `lunarlight-crypto` reads them: one-byte
 * tags, definite lengths in their shortest form, and unsigned integers. A second spelling of the
 * same key is refused, as DER refuses it.
 *
 * A reader hands out one element at a time from the bytes it was given.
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

    public const string RSA_ENCRYPTION = "\x2A\x86\x48\x86\xF7\x0D\x01\x01\x01";
    public const string EC_PUBLIC_KEY = "\x2A\x86\x48\xCE\x3D\x02\x01";
    public const string P256 = "\x2A\x86\x48\xCE\x3D\x03\x01\x07";
    public const string P384 = "\x2B\x81\x04\x00\x22";
    public const string ED25519 = "\x2B\x65\x70";

    /** The most bytes of DER a key is read from, and of text: twice that, for base64 and its lines. */
    public const int MOST_KEY_BYTES = 32 * 1024;

    public function __construct(#[SensitiveParameter] private string $rest) {}

    /** The tag of the next element, without reading it. */
    public function peek(): ?int
    {
        return $this->rest === '' ? null : \ord($this->rest[0]);
    }

    /**
     * The tag and the content of the next element.
     *
     * @return ?array{int, string}
     */
    public function any(): ?array
    {
        if (\strlen($this->rest) < 2 || (\ord($this->rest[0]) & 0x1F) === 0x1F) {
            return null;
        }
        $tag = \ord($this->rest[0]);
        $length = \ord($this->rest[1]);
        $start = 2;
        if ($length >= 0x80) {
            $count = $length & 0x7F;
            $bytes = substr($this->rest, 2, $count);
            if ($count === 0 || $count > 4 || \strlen($bytes) < $count || $bytes[0] === "\0") {
                return null;
            }
            $length = (int) hexdec(bin2hex($bytes));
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

    /** The content of the next element, which must have the tag `tag`. */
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

    /** The unsigned value of the next `INTEGER`, without the zero that keeps it positive. */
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

    /** Whether every byte has been read. */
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

    /**
     * The label and the DER of the one PEM block that is the whole of `text`, with only white
     * space around it.
     *
     * @return ?array{string, string}
     */
    public static function unarmour(#[SensitiveParameter] string $text): ?array
    {
        if (!Utf8::is($text)) {
            return null;
        }
        $trimmed = Text::trimmed($text);
        $opened = str_starts_with($trimmed, '-----BEGIN ') ? substr($trimmed, \strlen('-----BEGIN ')) : '';
        $at = strpos($opened, '-----');
        if ($at === false) {
            return null;
        }
        $label = substr($opened, 0, $at);
        $after = substr($opened, $at + 5);
        $rest = substr($after, 0, -5);
        $end = strrpos($rest, '-----END ');
        if (!str_ends_with($after, '-----') || $end === false || substr($rest, $end + 9) !== $label) {
            return null;
        }
        $inner = substr($rest, 0, $end);
        if (str_contains($inner, '-----')) {
            return null;
        }
        $quads = str_split(str_replace([' ', "\t", "\n", "\f", "\r"], '', $inner), 4);
        $der = '';
        $last = \count($quads) - 1;
        foreach ($quads as $index => $quad) {
            $decoded = self::base64($quad);
            // A quad that is padded ends the block.
            if ($decoded === null || ($index < $last && str_ends_with($quad, '='))) {
                return null;
            }
            $der .= $decoded;
        }

        return [$label, $der];
    }

    /** The bytes of the standard base64 `text`, where it is written exactly as an encoder writes it. */
    public static function base64(#[SensitiveParameter] string $text): ?string
    {
        $decoded = base64_decode($text, true);

        return \is_string($decoded) && base64_encode($decoded) === $text ? $decoded : null;
    }

    /**
     * The key a PEM `PUBLIC KEY` or `RSA PUBLIC KEY` block holds, or nothing where it holds none
     * that is read: its kind, and its numbers, an RSA key's modulus and exponent without leading
     * zeros, an Ed25519 key's bytes, or an EC key's point.
     *
     * @return ?array{string, list<non-empty-string>}
     */
    public static function publicKey(#[SensitiveParameter] string $pem): ?array
    {
        if (\strlen($pem) > 2 * self::MOST_KEY_BYTES) {
            return null;
        }
        [$label, $der] = self::unarmour($pem) ?? ['', ''];
        if (\strlen($der) > self::MOST_KEY_BYTES) {
            return null;
        }

        return match ($label) {
            'PUBLIC KEY' => self::spki($der),
            'RSA PUBLIC KEY' => self::pkcs1($der),
            default => null,
        };
    }

    /** @return ?array{string, list<non-empty-string>} */
    private static function spki(#[SensitiveParameter] string $der): ?array
    {
        $info = new self(self::whole($der, self::SEQUENCE) ?? '');
        $algorithm = new self($info->element(self::SEQUENCE) ?? '');
        $bits = $info->element(self::BIT_STRING);
        $oid = $algorithm->element(self::OID);
        if ($bits === null || !str_starts_with($bits, "\0") || !$info->empty() || $oid === null) {
            return null;
        }
        $key = substr($bits, 1);
        if ($oid === self::RSA_ENCRYPTION) {
            $parameters = $algorithm->peek() === self::NULL ? $algorithm->element(self::NULL) : null;

            return $algorithm->empty() && ($parameters ?? '') === '' ? self::pkcs1($key) : null;
        }
        if ($oid === self::EC_PUBLIC_KEY) {
            $curve = $algorithm->element(self::OID);
            $kind = $curve === null ? null : self::curveOf($curve);
            $length = $kind === 'ec_p256' ? 32 : 48;
            $holds = $algorithm->empty() && \strlen($key) === 1 + 2 * $length && $key[0] === "\x04";

            return $kind !== null && $holds ? [$kind, [$key]] : null;
        }
        $ed25519 = $oid === self::ED25519 && $algorithm->empty() && \strlen($key) === 32;

        return $ed25519 ? ['ed25519', [$key]] : null;
    }

    /** The curve an object identifier names, where it is one that is read. */
    public static function curveOf(#[SensitiveParameter] string $oid): ?string
    {
        return match ($oid) {
            self::P256 => 'ec_p256',
            self::P384 => 'ec_p384',
            default => null,
        };
    }

    /** @return ?array{string, list<non-empty-string>} */
    private static function pkcs1(#[SensitiveParameter] string $der): ?array
    {
        $numbers = new self(self::whole($der, self::SEQUENCE) ?? '');
        $modulus = ltrim($numbers->unsigned() ?? '', "\0");
        $exponent = ltrim($numbers->unsigned() ?? '', "\0");
        $sound = $numbers->empty()
            && $modulus !== ''
            && \strlen($modulus) <= 2048
            && $exponent !== ''
            && \strlen($exponent) <= \strlen($modulus);

        return $sound ? ['rsa', [$modulus, $exponent]] : null;
    }

    /** How many bits an RSA key's modulus `modulus` has, from its first bit that is set. */
    public static function bits(#[SensitiveParameter] string $modulus): int
    {
        if ($modulus === '') {
            return 0;
        }

        return \strlen($modulus) * 8 - 8 + \strlen(decbin(\ord($modulus[0]))) - (int) ($modulus[0] === "\0");
    }

    /** The DER of an element of tag `tag` holding `content`. */
    public static function write(int $tag, #[SensitiveParameter] string $content): string
    {
        $length = \strlen($content);
        $head = match (true) {
            $length < 0x80 => \chr($length),
            $length < 0x100 => "\x81" . \chr($length),
            default => "\x82" . pack('n', $length),
        };

        return \chr($tag) . $head . $content;
    }

    /** The unsigned big-endian `value` as one DER `INTEGER`. */
    public static function integer(#[SensitiveParameter] string $value): string
    {
        $trimmed = ltrim($value, "\0");

        return $trimmed === '' || \ord($trimmed[0]) >= 0x80
            ? self::write(self::INTEGER, "\0" . $trimmed)
            : self::write(self::INTEGER, $trimmed);
    }

    /**
     * The signature the DER `Ecdsa-Sig-Value` `der` holds, as `r` and `s` at `length` bytes each.
     */
    public static function fromDer(#[SensitiveParameter] string $der, int $length): ?string
    {
        $numbers = new self(self::whole($der, self::SEQUENCE) ?? '');
        $r = $numbers->unsigned();
        $s = $numbers->unsigned();
        if ($r === null || $s === null || !$numbers->empty() || \strlen($r) > $length || \strlen($s) > $length) {
            return null;
        }

        return str_pad($r, $length, "\0", STR_PAD_LEFT) . str_pad($s, $length, "\0", STR_PAD_LEFT);
    }

    /** The signature `fixed`, `r` and `s` at the full length of the curve, as the DER of an `Ecdsa-Sig-Value`. */
    public static function toDer(#[SensitiveParameter] string $fixed): string
    {
        $half = intdiv(\strlen($fixed), 2);

        return self::write(
            self::SEQUENCE,
            self::integer(substr($fixed, 0, $half)) . self::integer(substr($fixed, $half)),
        );
    }

    /** `der` armoured as PEM under `label`, as OpenSSL reads it. */
    public static function pem(#[SensitiveParameter] string $label, #[SensitiveParameter] string $der): string
    {
        return "-----BEGIN {$label}-----\n" . chunk_split(base64_encode($der), 64, "\n") . "-----END {$label}-----\n";
    }
}
