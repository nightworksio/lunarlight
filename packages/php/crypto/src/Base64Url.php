<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use SensitiveParameter;

/**
 * Base64url without padding (RFC 4648, section 5), which a JWT, a JWK and a PKCE verifier are
 * written in.
 *
 * JWS writes it without padding and with nothing in the bits after the last byte, so it is read
 * in that one spelling: a token or a key with two spellings is two to whatever remembers the ones
 * it has seen.
 */
final class Base64Url
{
    public static function encoded(#[SensitiveParameter] string $bytes): string
    {
        return rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
    }

    /**
     * The bytes `text` writes, or nothing where it is not base64url without padding as an encoder
     * writes it: no other character, no length a byte cannot end at, and no bit left over set.
     */
    public static function decoded(#[SensitiveParameter] string $text): ?string
    {
        if (preg_match('/^[A-Za-z0-9_-]*$/D', $text) !== 1 || \strlen($text) % 4 === 1) {
            return null;
        }
        $bytes = (string) base64_decode(strtr($text, '-_', '+/'), true);

        return self::encoded($bytes) === $text ? $bytes : null;
    }
}
