<?php

declare(strict_types=1);

namespace Lunarlight\CryptoRustCrypto;

use Lunarlight\Crypto\AgreementPrivateKey;
use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\Secret\Secret;
use OpenSSLAsymmetricKey;
use SensitiveParameter;

/**
 * Elliptic curve Diffie-Hellman on P-256 with OpenSSL, as the Rust implementation of the ports
 * agrees a secret: the `x` coordinate of the point a private scalar makes of a public point.
 *
 * A public point is taken only where OpenSSL reads it as one on the curve, and a private scalar
 * only where it is not zero and is below the curve's order; either otherwise is refused.
 */
final class Agreement
{
    /** The order of P-256, big-endian: a scalar is below it. */
    private const string ORDER = "\xff\xff\xff\xff\x00\x00\x00\x00\xff\xff\xff\xff\xff\xff\xff\xff"
        . "\xbc\xe6\xfa\xad\xa7\x17\x9e\x84\xf3\xb9\xca\xc2\xfc\x63\x25\x51";

    /** RFC 5915's `ECPrivateKey` of a scalar on P-256, up to the scalar, and after it, its curve. */
    private const string SEC1_BEFORE = "\x30\x31\x02\x01\x01\x04\x20";

    private const string SEC1_AFTER = "\xa0\x0a\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07";

    /** A `SubjectPublicKeyInfo` of a point on P-256, up to the point. */
    private const string SPKI_BEFORE = "\x30\x59\x30\x13\x06\x07\x2a\x86\x48\xce\x3d\x02\x01"
        . "\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07\x03\x42\x00";

    /**
     * The secret `key` agrees with `with`.
     *
     * @throws CryptoError as `refused` where `with` is not on the curve or `key` is not a scalar of it
     */
    public static function agreed(AgreementPrivateKey $key, AgreementPublicKey $with): Secret
    {
        $refused = new CryptoError(Failure::Refused, $key->name());
        $private = self::private($key->secret()->expose()) ?? throw $refused;
        $public = self::public($with->bytes) ?? throw $refused;

        return Secret::of(self::agree($private, $public) ?? throw $refused);
    }

    /**
     * The public half of `key`, uncompressed: what is handed out so that others can agree a secret
     * with it.
     *
     * @throws CryptoError as `refused` where `key` is not a scalar of the curve
     */
    public static function agreementPublic(AgreementPrivateKey $key): AgreementPublicKey
    {
        $private = self::private($key->secret()->expose()) ?? throw new CryptoError(Failure::Refused, $key->name());

        return self::half($private);
    }

    /** @internal Whether the 32 bytes `scalar` are a scalar of the curve: not zero, and below its order. */
    public static function takes(#[SensitiveParameter] string $scalar): bool
    {
        return \strlen($scalar) === 32 && $scalar !== str_repeat("\0", 32) && strcmp($scalar, self::ORDER) < 0;
    }

    /** @internal The key OpenSSL holds for the scalar `scalar`, or nothing where it is none of the curve's. */
    public static function private(#[SensitiveParameter] string $scalar): ?OpenSSLAsymmetricKey
    {
        if (!self::takes($scalar)) {
            return null;
        }
        $der = self::SEC1_BEFORE . $scalar . self::SEC1_AFTER;
        $pem = "-----BEGIN EC PRIVATE KEY-----\n" . chunk_split(base64_encode($der), 64, "\n")
            . "-----END EC PRIVATE KEY-----\n";
        $key = openssl_pkey_get_private($pem);
        sodium_memzero($der);
        sodium_memzero($pem);

        return $key === false ? null : $key;
    }

    /** @internal The public half of `key`, uncompressed: `0x04`, then `x` and `y` at their full length. */
    public static function half(OpenSSLAsymmetricKey $key): AgreementPublicKey
    {
        $details = openssl_pkey_get_details($key);
        $ec = \is_array($details) && \is_array($details['ec'] ?? null) ? $details['ec'] : [];
        $coordinate = static fn(mixed $value): string
            => str_pad(\is_string($value) ? $value : '', 32, "\0", STR_PAD_LEFT);

        return AgreementPublicKey::of("\x04" . $coordinate($ec['x'] ?? null) . $coordinate($ec['y'] ?? null));
    }

    /** @internal The key OpenSSL holds for the point `point`, or nothing where it is not on the curve. */
    public static function public(#[SensitiveParameter] string $point): ?OpenSSLAsymmetricKey
    {
        $der = self::SPKI_BEFORE . $point;
        $pem = "-----BEGIN PUBLIC KEY-----\n" . chunk_split(base64_encode($der), 64, "\n")
            . "-----END PUBLIC KEY-----\n";
        $public = openssl_pkey_get_public($pem);
        self::forget();

        return $public === false ? null : $public;
    }

    /** @internal The secret `key` agrees with `public`, or nothing where OpenSSL does not agree one. */
    public static function agree(OpenSSLAsymmetricKey $key, OpenSSLAsymmetricKey $public): ?string
    {
        $secret = openssl_pkey_derive($public, $key);
        self::forget();

        return $secret === false ? null : $secret;
    }

    /** Lets go of the reasons OpenSSL queued for what it refused, which are no later call's answer. */
    private static function forget(): void
    {
        do {
            $queued = openssl_error_string();
        } while ($queued !== false);
    }
}
