<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * A JSON Web Signature written in its compact form (RFC 7515, section 7.1): what is signed, and the
 * token. {@see Compact} reads one.
 */
final class Jws
{
    /**
     * What a token signs: its header and its payload, each in base64url, joined by a dot. The header
     * is the caller's to write, with the `alg` the token is signed under; the bytes are signed as
     * they are given, so a writer that wants the same token from every language writes the same
     * bytes.
     */
    public static function signingInput(
        #[SensitiveParameter]
        string $header,
        #[SensitiveParameter]
        string $payload,
    ): string {
        return Base64Url::encoded($header) . '.' . Base64Url::encoded($payload);
    }

    /** The token of `input` and `signature`: the input, a dot, and the signature in base64url. */
    public static function compact(#[SensitiveParameter] string $input, #[SensitiveParameter] string $signature): string
    {
        return "{$input}." . Base64Url::encoded($signature);
    }

    /**
     * The token of `header` and `payload`, signed by `sign` with `key` under `algorithm`. It is a
     * bearer's credential, so it is answered as a secret.
     *
     * @param callable(Algorithm, SharedKey|PrivateKey, string): string $sign the signature of a
     *                                                                        message, as an
     *                                                                        implementation of the
     *                                                                        ports makes it; what it
     *                                                                        throws is thrown
     */
    public static function sign(
        callable $sign,
        Algorithm $algorithm,
        SharedKey|PrivateKey $key,
        #[SensitiveParameter]
        string $header,
        #[SensitiveParameter]
        string $payload,
    ): Secret {
        $input = self::signingInput($header, $payload);

        return Secret::of(self::compact($input, $sign($algorithm, $key, $input)));
    }
}
