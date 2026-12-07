<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

/** An algorithm a JWT is signed with, by its JWS name (RFC 7518, section 3.1; RFC 8037). */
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

    /** The hash it signs over, as `hash()` names it; SHA-512 for Ed25519, which hashes on its own. */
    public function hash(): string
    {
        return match ($this) {
            self::HS256, self::RS256, self::PS256, self::ES256 => 'sha256',
            self::HS384, self::RS384, self::PS384, self::ES384 => 'sha384',
            self::HS512, self::RS512, self::PS512, self::EdDSA => 'sha512',
        };
    }
}
