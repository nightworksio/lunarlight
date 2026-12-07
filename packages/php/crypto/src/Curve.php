<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use Lunarlight\Crypto\Internal\Der;
use SensitiveParameter;

/**
 * An elliptic curve a key is on, by the name a JWK's `crv` gives it (RFC 7518, section 6.2.1.1).
 *
 * A signature on it is two integers, `r` and `s`. JWS and HTTP Message Signatures write each at
 * the full length of the curve, one after the other; X.509, TLS and OpenSSL write the DER of an
 * `Ecdsa-Sig-Value` (RFC 3279, section 2.2.3). A reader of one form converts at its own edge,
 * through here.
 */
enum Curve: string
{
    /** NIST P-256, `secp256r1`. */
    case P256 = 'P-256';

    /** NIST P-384, `secp384r1`. */
    case P384 = 'P-384';

    /** The name a JWK's `crv` gives the curve. */
    public function jwk(): string
    {
        return $this->value;
    }

    /** The bytes of one coordinate of a point, and of a private key, on the curve. */
    public function length(): int
    {
        return match ($this) {
            self::P256 => 32,
            self::P384 => 48,
        };
    }

    /** The bytes of a signature on the curve at its fixed length: `r` and `s`, each as long as the curve. */
    public function signatureLength(): int
    {
        return 2 * $this->length();
    }

    /**
     * The signature the DER `Ecdsa-Sig-Value` `der` holds, as `r` and `s` at the full length of
     * the curve.
     *
     * Nothing is answered where `der` is not one `SEQUENCE` of two positive `INTEGER`s in their
     * shortest form with nothing after them, or where either is longer than the curve: no
     * signature on the curve is written so, and a second spelling of a signature is a second
     * signature to whatever remembers the ones it has seen. Whether the two numbers are a
     * signature at all is the verifier's to say.
     */
    public function signatureFromDer(#[SensitiveParameter] string $der): ?string
    {
        $length = $this->length();
        $numbers = new Der(Der::whole($der, Der::SEQUENCE) ?? '');
        $r = $numbers->unsigned();
        $s = $numbers->unsigned();
        if ($r === null || $s === null || !$numbers->empty() || \strlen($r) > $length || \strlen($s) > $length) {
            return null;
        }

        return str_pad($r, $length, "\0", STR_PAD_LEFT) . str_pad($s, $length, "\0", STR_PAD_LEFT);
    }

    /**
     * The signature `fixed`, which is `r` and `s` at the full length of the curve, as the DER of an
     * `Ecdsa-Sig-Value`. Nothing is answered where `fixed` is not exactly as long as the two are on
     * the curve.
     */
    public function signatureToDer(#[SensitiveParameter] string $fixed): ?string
    {
        if (\strlen($fixed) !== $this->signatureLength()) {
            return null;
        }
        $length = $this->length();

        return Der::write(
            Der::SEQUENCE,
            Der::integer(substr($fixed, 0, $length)) . Der::integer(substr($fixed, $length)),
        );
    }

    /** @internal The content of the curve's object identifier. */
    public function oid(): string
    {
        return match ($this) {
            self::P256 => Der::P256,
            self::P384 => Der::P384,
        };
    }

    /**
     * @internal The curve the content of an object identifier names.
     *
     * @throws KeyError as `unsupported` where it names another
     */
    public static function ofOid(#[SensitiveParameter] string $oid): self
    {
        return match ($oid) {
            Der::P256 => self::P256,
            Der::P384 => self::P384,
            default => throw new KeyError(Reason::Unsupported),
        };
    }
}
