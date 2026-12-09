<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use SensitiveParameter;

/**
 * The public half of a key pair an agreement is made with: a point on P-256 with both of its
 * coordinates, `0x04` and then `x` and `y`, 32 bytes each, as a browser hands out `p256dh`. It is
 * no secret. Whether the point is on the curve is the implementation's to say, as Rust's says it.
 */
final readonly class AgreementPublicKey
{
    /** The bytes of an uncompressed point on P-256. */
    public const int LENGTH = 65;

    private function __construct(
        /** The point's bytes. */
        #[SensitiveParameter]
        public string $bytes,
    ) {}

    /**
     * The key whose point `bytes` writes.
     *
     * @throws KeyError as `invalid` where they are not {@see self::LENGTH}, and as `unsupported`
     *                  where they do not start with `0x04`
     */
    public static function of(#[SensitiveParameter] string $bytes): self
    {
        if (\strlen($bytes) !== self::LENGTH) {
            throw new KeyError(Reason::Invalid);
        }

        return $bytes[0] === "\x04" ? new self($bytes) : throw new KeyError(Reason::Unsupported);
    }

    /**
     * The key whose point `text` writes in base64url without padding, as `p256dh` is written.
     *
     * @throws KeyError as `encoding` where it is not, and as {@see self::of()} refuses
     */
    public static function fromBase64url(#[SensitiveParameter] string $text): self
    {
        return self::of(Base64Url::decoded($text) ?? throw new KeyError(Reason::Encoding));
    }

    /** The point in base64url without padding. */
    public function base64url(): string
    {
        return Base64Url::encoded($this->bytes);
    }
}
