<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

/**
 * A signature algorithm, named as the Rust crate names it, with the names JWS (RFC 7518, section
 * 3.1; RFC 8037, section 3.1), HTTP Message Signatures and COSE give it read and written by
 * {@see Algorithm::jws()}, {@see Algorithm::http()} and {@see Algorithm::cose()}.
 *
 * The set is what JWS, HTTP Message Signatures (RFC 9421), COSE (RFC 9053) and X.509 certificates
 * sign with, so a token, a signed request, a passkey and a certificate name their algorithm in it.
 * An ECDSA signature is `r` and `s` at the full length of the curve, one after the other, as JWS
 * and HTTP Message Signatures write it; {@see Curve::signatureFromDer()} reads the DER that OpenSSL
 * writes. An RSA-PSS signature is salted with as many bytes as its hash has, and masked with MGF1
 * over the same hash. An ML-DSA signature (FIPS 204) is of the message itself, with an empty
 * context.
 *
 * Two are checked and never made, as {@see Algorithm::signs()} says: RSA over SHA-1, which a TPM
 * still attests with, and ML-DSA, whose private keys are not read here. Neither has a JWS name, so
 * no token can ask for one; a caller that reads a COSE algorithm opts in to SHA-1 by accepting it.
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
    /** RSASSA-PKCS1-v1_5 over SHA-1, checked and never made: a TPM's attestation is still signed with it (RFC 8812). */
    case RsaPkcs1Sha1;
    /** RSASSA-PSS over SHA-256. */
    case RsaPssSha256;
    /** RSASSA-PSS over SHA-384. */
    case RsaPssSha384;
    /** RSASSA-PSS over SHA-512. */
    case RsaPssSha512;
    /** ECDSA on P-256 over SHA-256. */
    case EcdsaP256Sha256;
    /** ECDSA on P-256 over SHA-384, whose hash is cut to the curve's 256 bits, as a certificate may be signed. */
    case EcdsaP256Sha384;
    /** ECDSA on P-384 over SHA-256, as a certificate may be signed. */
    case EcdsaP384Sha256;
    /** ECDSA on P-384 over SHA-384. */
    case EcdsaP384Sha384;
    /** Ed25519, which hashes the message itself. */
    case Ed25519;
    /** ML-DSA-44 (FIPS 204), checked and never made here. */
    case MlDsa44;
    /** ML-DSA-65, checked and never made here. */
    case MlDsa65;
    /** ML-DSA-87, checked and never made here. */
    case MlDsa87;

    /** The numbers RFC 9864 gives an algorithm by its curve, read beside those of {@see Algorithm::cose()}. */
    private const array BY_CURVE = [-9 => self::EcdsaP256Sha256, -51 => self::EcdsaP384Sha384, -19 => self::Ed25519];

    /** The kind of key the algorithm signs and verifies with. */
    public function key(): KeyKind
    {
        return match ($this) {
            self::HmacSha256, self::HmacSha384, self::HmacSha512 => KeyKind::Shared,
            self::RsaPkcs1Sha256,
            self::RsaPkcs1Sha384,
            self::RsaPkcs1Sha512,
            self::RsaPkcs1Sha1,
            self::RsaPssSha256,
            self::RsaPssSha384,
            self::RsaPssSha512 => KeyKind::Rsa,
            self::EcdsaP256Sha256, self::EcdsaP256Sha384 => KeyKind::EcP256,
            self::EcdsaP384Sha256, self::EcdsaP384Sha384 => KeyKind::EcP384,
            self::Ed25519 => KeyKind::Ed25519,
            self::MlDsa44 => KeyKind::MlDsa44,
            self::MlDsa65 => KeyKind::MlDsa65,
            self::MlDsa87 => KeyKind::MlDsa87,
        };
    }

    /**
     * Whether a signature is made under the algorithm here, and not only checked: neither RSA over
     * SHA-1, which nothing new is signed with, nor ML-DSA, whose private keys are not read here, is
     * made.
     */
    public function signs(): bool
    {
        return !\in_array($this, [self::RsaPkcs1Sha1, self::MlDsa44, self::MlDsa65, self::MlDsa87], true);
    }

    /**
     * The name JWS gives the algorithm in a header's `alg` and a JWK's `alg` (RFC 7518, section
     * 3.1; RFC 8037, section 3.1), where it has one. ECDSA with the hash of the other curve, RSA
     * over SHA-1 and ML-DSA have none, so no token is signed or checked with them.
     */
    public function jws(): ?string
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
            default => null,
        };
    }

    /**
     * The name the algorithm is shown by: its JWS name, which every reader of a token knows, and
     * one without by the name COSE gives it, or as the ECDSA it is.
     */
    public function name(): string
    {
        return $this->jws() ?? match ($this) {
            self::RsaPkcs1Sha1 => 'RS1',
            self::EcdsaP256Sha384 => 'ES384 on P-256',
            self::EcdsaP384Sha256 => 'ES256 on P-384',
            self::MlDsa44 => 'ML-DSA-44',
            self::MlDsa65 => 'ML-DSA-65',
            default => 'ML-DSA-87',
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
     * The number COSE gives the algorithm in a key's `alg` and a signature's header (RFC 9053,
     * RFC 8812, and FIPS 204's in IANA's registry), where it has one. ECDSA is named as a passkey
     * names it, by the hash: `-7` on P-256 and `-35` on P-384, each of which a key on the other
     * curve does not fit.
     */
    public function cose(): ?int
    {
        return match ($this) {
            self::HmacSha256 => 5,
            self::HmacSha384 => 6,
            self::HmacSha512 => 7,
            self::RsaPkcs1Sha256 => -257,
            self::RsaPkcs1Sha384 => -258,
            self::RsaPkcs1Sha512 => -259,
            self::RsaPkcs1Sha1 => -65535,
            self::RsaPssSha256 => -37,
            self::RsaPssSha384 => -38,
            self::RsaPssSha512 => -39,
            self::EcdsaP256Sha256 => -7,
            self::EcdsaP384Sha384 => -35,
            self::Ed25519 => -8,
            self::MlDsa44 => -48,
            self::MlDsa65 => -49,
            self::MlDsa87 => -50,
            default => null,
        };
    }

    /**
     * The algorithm COSE numbers `number`. The numbers RFC 9864 gives an algorithm by its curve are
     * read as well: `-9` for ECDSA on P-256 over SHA-256, `-51` on P-384 over SHA-384, and `-19`
     * for Ed25519.
     */
    public static function fromCose(int $number): ?self
    {
        return self::BY_CURVE[$number]
            ?? array_find(self::cases(), static fn(self $algorithm): bool => $algorithm->cose() === $number);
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
     * The hash the algorithm signs over, as OpenSSL names it: SHA-512 for Ed25519 and SHAKE256 for
     * ML-DSA, which hash the message on their own.
     */
    public function hash(): string
    {
        return match ($this) {
            self::RsaPkcs1Sha1 => 'sha1',
            self::HmacSha256,
            self::RsaPkcs1Sha256,
            self::RsaPssSha256,
            self::EcdsaP256Sha256,
            self::EcdsaP384Sha256 => 'sha256',
            self::HmacSha384,
            self::RsaPkcs1Sha384,
            self::RsaPssSha384,
            self::EcdsaP384Sha384,
            self::EcdsaP256Sha384 => 'sha384',
            self::HmacSha512, self::RsaPkcs1Sha512, self::RsaPssSha512, self::Ed25519 => 'sha512',
            self::MlDsa44, self::MlDsa65, self::MlDsa87 => 'shake256',
        };
    }
}
