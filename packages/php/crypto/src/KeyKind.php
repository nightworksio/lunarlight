<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

/** The kind of key a signature is made or checked with, by its name in every language. A curve is part of it. */
enum KeyKind: string
{
    /** A secret both sides hold, for an HMAC. */
    case Shared = 'shared';

    /** An RSA key. */
    case Rsa = 'rsa';

    /** An elliptic curve key on P-256, for ECDSA on it. */
    case EcP256 = 'ec_p256';

    /** An elliptic curve key on P-384, for ECDSA on it. */
    case EcP384 = 'ec_p384';

    /** An Ed25519 key. */
    case Ed25519 = 'ed25519';

    /** The kind's name, in `snake_case`: the same in every language, whatever the message is worded as. */
    public function name(): string
    {
        return $this->value;
    }

    /** The kind of a key on `curve`. */
    public static function ec(Curve $curve): self
    {
        return match ($curve) {
            Curve::P256 => self::EcP256,
            Curve::P384 => self::EcP384,
        };
    }

    /** The curve of an elliptic curve key, and nothing for a key of another kind. */
    public function curve(): ?Curve
    {
        return match ($this) {
            self::EcP256 => Curve::P256,
            self::EcP384 => Curve::P384,
            default => null,
        };
    }

    /** The kind as a sentence names it. */
    public function described(): string
    {
        return match ($this) {
            self::Shared => 'a shared secret',
            self::Rsa => 'an RSA key',
            self::EcP256 => 'an EC key on P-256',
            self::EcP384 => 'an EC key on P-384',
            self::Ed25519 => 'an Ed25519 key',
        };
    }
}
