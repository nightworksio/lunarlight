<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

/**
 * A signature algorithm, named as the Rust crate names it, with the names JWS (RFC 7518, section
 * 3.1; RFC 8037, section 3.1) and HTTP Message Signatures give it read and written by
 * {@see Algorithm::jws()} and {@see Algorithm::http()}.
 *
 * The set is what JWS and HTTP Message Signatures (RFC 9421) sign with, so a token and a signed
 * request name their algorithm in it. An ECDSA signature is `r` and `s` at the full length of the
 * curve, one after the other, as both of those write it; {@see Curve::signatureFromDer()} reads
 * the DER that OpenSSL writes. An RSA-PSS signature is salted with as many bytes as its hash has,
 * and masked with MGF1 over the same hash.
 */
enum Algorithm
{
    /** HMAC over SHA-256. */
    case HmacSha256;
    /** HMAC over SHA-384. */
    case HmacSha384;
    /** HMAC over SHA-512. */
    case HmacSha512;
    /** RSASSA-PKCS1-v1_5 over SHA-256. */
    case RsaPkcs1Sha256;
    /** RSASSA-PKCS1-v1_5 over SHA-384. */
    case RsaPkcs1Sha384;
    /** RSASSA-PKCS1-v1_5 over SHA-512. */
    case RsaPkcs1Sha512;
    /** RSASSA-PSS over SHA-256. */
    case RsaPssSha256;
    /** RSASSA-PSS over SHA-384. */
    case RsaPssSha384;
    /** RSASSA-PSS over SHA-512. */
    case RsaPssSha512;
    /** ECDSA on P-256 over SHA-256. */
    case EcdsaP256Sha256;
    /** ECDSA on P-384 over SHA-384. */
    case EcdsaP384Sha384;
    /** Ed25519, which hashes the message itself. */
    case Ed25519;

    /** The kind of key the algorithm signs and verifies with. */
    public function key(): KeyKind
    {
        return match ($this) {
            self::HmacSha256, self::HmacSha384, self::HmacSha512 => KeyKind::Shared,
            self::RsaPkcs1Sha256,
            self::RsaPkcs1Sha384,
            self::RsaPkcs1Sha512,
            self::RsaPssSha256,
            self::RsaPssSha384,
            self::RsaPssSha512 => KeyKind::Rsa,
            self::EcdsaP256Sha256 => KeyKind::EcP256,
            self::EcdsaP384Sha384 => KeyKind::EcP384,
            self::Ed25519 => KeyKind::Ed25519,
        };
    }

    /**
     * The name JWS gives the algorithm in a header's `alg` and a JWK's `alg` (RFC 7518, section
     * 3.1; RFC 8037, section 3.1).
     */
    public function jws(): string
    {
        return match ($this) {
            self::HmacSha256 => 'HS256',
            self::HmacSha384 => 'HS384',
            self::HmacSha512 => 'HS512',
            self::RsaPkcs1Sha256 => 'RS256',
            self::RsaPkcs1Sha384 => 'RS384',
            self::RsaPkcs1Sha512 => 'RS512',
            self::RsaPssSha256 => 'PS256',
            self::RsaPssSha384 => 'PS384',
            self::RsaPssSha512 => 'PS512',
            self::EcdsaP256Sha256 => 'ES256',
            self::EcdsaP384Sha384 => 'ES384',
            self::Ed25519 => 'EdDSA',
        };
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
        return $name === 'Ed25519'
            ? self::Ed25519
            : array_find(self::cases(), static fn(self $algorithm): bool => $algorithm->jws() === $name);
    }

    /**
     * The name HTTP Message Signatures give the algorithm in a signature's `alg` parameter
     * (RFC 9421, section 6.2.2), where its registry has one.
     */
    public function http(): ?string
    {
        return match ($this) {
            self::HmacSha256 => 'hmac-sha256',
            self::RsaPkcs1Sha256 => 'rsa-v1_5-sha256',
            self::RsaPssSha512 => 'rsa-pss-sha512',
            self::EcdsaP256Sha256 => 'ecdsa-p256-sha256',
            self::EcdsaP384Sha384 => 'ecdsa-p384-sha384',
            self::Ed25519 => 'ed25519',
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
            self::HmacSha256, self::RsaPkcs1Sha256, self::RsaPssSha256, self::EcdsaP256Sha256 => 'sha256',
            self::HmacSha384, self::RsaPkcs1Sha384, self::RsaPssSha384, self::EcdsaP384Sha384 => 'sha384',
            self::HmacSha512, self::RsaPkcs1Sha512, self::RsaPssSha512, self::Ed25519 => 'sha512',
        };
    }
}
