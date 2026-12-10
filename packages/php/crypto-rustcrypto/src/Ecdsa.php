<?php

declare(strict_types=1);

namespace Lunarlight\CryptoRustCrypto;

use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\PrivateKey;
use SensitiveParameter;

/**
 * ECDSA on P-256 and P-384 with OpenSSL, refusing a key as the Rust implementation of the ports
 * refuses it.
 *
 * OpenSSL takes a key's two halves as they are written, and signs with the private value whatever
 * public point is written beside it. A signature from such a key holds by no point anyone was
 * given, and a VAPID token names the point, so a key whose point is not its own is refused here, as
 * the Rust implementation refuses it when it reads the key: the signature is checked by the point
 * before it is handed out.
 */
final class Ecdsa
{
    /**
     * The signature of `message` by `key` under `algorithm`, ECDSA on P-256 or P-384 over SHA-256 or
     * SHA-384, at the fixed length JWS writes, and nothing where the key is not on the algorithm's
     * curve or the algorithm is not ECDSA's. A signature is random, so no two are the same.
     *
     * @throws CryptoError as `refused`, naming the key's secret, where OpenSSL cannot read the key,
     *                     or its public point is not its private value's
     */
    public static function signed(
        Algorithm $algorithm,
        PrivateKey $key,
        #[SensitiveParameter]
        string $message,
    ): ?string {
        $curve = $algorithm->key()->curve();
        if ($curve === null || !$algorithm->fits($key->kind())) {
            return null;
        }
        $refused = new CryptoError(Failure::Refused, $key->name());
        $made = openssl_pkey_get_private($key->toPem()->expose());
        if ($made === false) {
            throw $refused;
        }
        $der = '';
        // A signature OpenSSL could not make is none, which the check by the point refuses.
        openssl_sign($message, $der, $made, $algorithm->hash());
        $der = \is_string($der) ? $der : '';
        // OpenSSL answers the point written beside the private value, not one it works out.
        $details = openssl_pkey_get_details($made);
        $point = \is_array($details) && \is_string($details['key'] ?? null) ? $details['key'] : '';
        if (openssl_verify($message, $der, $point, $algorithm->hash()) !== 1) {
            throw $refused;
        }

        return $curve->signatureFromDer($der) ?? throw $refused;
    }
}
