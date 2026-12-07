<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

/**
 * A signature algorithm, by the name JWS gives it (RFC 7518, section 3.1; RFC 8037, section 3.1).
 *
 * The set is what JWS and HTTP Message Signatures (RFC 9421) sign with, so a token and a signed
 * request name their algorithm in it. An ECDSA signature is `r` and `s` at the full length of the
 * curve, one after the other, as both of those write it; {@see Curve::signatureFromDer()} reads
 * the DER that OpenSSL writes. An RSA-PSS signature is salted with as many bytes as its hash has,
 * and masked with MGF1 over the same hash.
 */
enum Algorithm: string
{
    /** HMAC over SHA-256. */
    case HS256 = 'HS256';
    /** HMAC over SHA-384. */
    case HS384 = 'HS384';
    /** HMAC over SHA-512. */
    case HS512 = 'HS512';
    /** RSASSA-PKCS1-v1_5 over SHA-256. */
    case RS256 = 'RS256';
    /** RSASSA-PKCS1-v1_5 over SHA-384. */
    case RS384 = 'RS384';
    /** RSASSA-PKCS1-v1_5 over SHA-512. */
    case RS512 = 'RS512';
    /** RSASSA-PSS over SHA-256. */
    case PS256 = 'PS256';
    /** RSASSA-PSS over SHA-384. */
    case PS384 = 'PS384';
    /** RSASSA-PSS over SHA-512. */
    case PS512 = 'PS512';
    /** ECDSA on P-256 over SHA-256. */
    case ES256 = 'ES256';
    /** ECDSA on P-384 over SHA-384. */
    case ES384 = 'ES384';
    /** Ed25519, which hashes the message itself. */
    case EdDSA = 'EdDSA';

    /** The kind of key the algorithm signs and verifies with. */
    public function key(): KeyKind
    {
        return match ($this) {
            self::HS256, self::HS384, self::HS512 => KeyKind::Shared,
            self::RS256, self::RS384, self::RS512, self::PS256, self::PS384, self::PS512 => KeyKind::Rsa,
            self::ES256 => KeyKind::EcP256,
            self::ES384 => KeyKind::EcP384,
            self::EdDSA => KeyKind::Ed25519,
        };
    }

    /** The name JWS gives the algorithm in a header's `alg` and a JWK's `alg`. */
    public function jws(): string
    {
        return $this->value;
    }

    /**
     * The algorithm JWS names `name`. The names are compared as they are written, as RFC 7515
     * compares them.
     *
     * `Ed25519` is read as well as `EdDSA`: RFC 9864 names the algorithm by its curve, where
     * `EdDSA` leaves the curve to the key.
     */
    public static function fromJws(string $name): ?self
    {
        return $name === 'Ed25519' ? self::EdDSA : self::tryFrom($name);
    }

    /**
     * The name HTTP Message Signatures give the algorithm in a signature's `alg` parameter
     * (RFC 9421, section 6.2.2), where its registry has one.
     */
    public function http(): ?string
    {
        return match ($this) {
            self::HS256 => 'hmac-sha256',
            self::RS256 => 'rsa-v1_5-sha256',
            self::PS512 => 'rsa-pss-sha512',
            self::ES256 => 'ecdsa-p256-sha256',
            self::ES384 => 'ecdsa-p384-sha384',
            self::EdDSA => 'ed25519',
            default => null,
        };
    }

    /** The algorithm HTTP Message Signatures name `name`. */
    public static function fromHttp(string $name): ?self
    {
        return array_find(self::cases(), static fn(self $algorithm): bool => $algorithm->http() === $name);
    }

    /** Whether a key of the kind `kind` is one the algorithm takes. */
    public function fits(KeyKind $kind): bool
    {
        return $this->key() === $kind;
    }

    /**
     * The hash it signs over, as `hash()` and OpenSSL name it; SHA-512 for Ed25519, which hashes
     * the message on its own.
     */
    public function hash(): string
    {
        return match ($this) {
            self::HS256, self::RS256, self::PS256, self::ES256 => 'sha256',
            self::HS384, self::RS384, self::PS384, self::ES384 => 'sha384',
            self::HS512, self::RS512, self::PS512, self::EdDSA => 'sha512',
        };
    }
}
