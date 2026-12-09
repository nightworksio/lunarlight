<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\JwkSet;
use Lunarlight\Crypto\JwsError;
use Lunarlight\Crypto\JwsReason;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\CryptoRustCrypto\Ed25519;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use SensitiveParameter;

/**
 * A signed token, read by the crypto package's {@see Compact} and checked against one of the
 * issuer's keys, as the Rust crate checks one through `crypto::jws`.
 *
 * @internal
 */
final class Token
{
    /** The most bytes a token is read from. */
    private const int MOST = 16 * 1024;

    /**
     * The fewest bits of an RSA key a token is checked with: a modulus of 256 bytes without its
     * leading zeros, which is what every implementation measures.
     */
    private const int FEWEST_RSA_BITS = 8 * 255 + 1;

    /**
     * The token `token`, with a refusal of its form naming `what`.
     *
     * @throws Refused
     */
    public static function read(#[SensitiveParameter] string $token, string $what): Compact
    {
        return self::asked(static fn(): Compact => Compact::read($token, self::MOST), $what);
    }

    /**
     * What `ask` answers, with what the crypto package refuses a token for as the refusal of a
     * delivery. A key that does not fit the algorithm is a token signed with an algorithm its key is
     * not for.
     *
     * @template T
     *
     * @param callable(): T $ask
     *
     * @return T
     *
     * @throws Refused
     */
    public static function asked(callable $ask, string $what): mixed
    {
        try {
            return $ask();
        } catch (JwsError $error) {
            throw match ($error->reason) {
                JwsReason::Malformed => new Refused(Reason::Malformed, $what),
                JwsReason::UnknownKey => new Refused(Reason::UnknownKey),
                JwsReason::UnusableKey => new Refused(Reason::UnusableKey),
                JwsReason::WrongSignature => new Refused(Reason::WrongSignature),
                JwsReason::Algorithm, JwsReason::UnfitKey => new Refused(Reason::Algorithm),
            };
        }
    }

    /**
     * Refuses a token none of `keys` signed under `algorithm`: the key it names, which fits the
     * algorithm, and is one worth checking with, an RSA key from {@see self::FEWEST_RSA_BITS} up.
     * Leading zero bytes add no bits, so a short key padded with zeros is still short. An RSA
     * signature is checked by OpenSSL, and an Ed25519 one by the crypto-rustcrypto package, which
     * refuses a point that fits more than one message. A signature that is no signature names the
     * token's place as `what`.
     *
     * @throws Refused
     */
    public static function signed(Compact $token, JwkSet $keys, Algorithm $algorithm, string $what): void
    {
        $key = self::asked(static fn() => $token->key($keys, $algorithm), $what);
        if ($key->public()?->takesFrom(self::FEWEST_RSA_BITS) !== true) {
            throw new Refused(Reason::UnusableKey);
        }
        self::asked(static fn() => $token->verify(self::verifies(...), $algorithm, $key), $what);
    }

    /** Whether `signature` is the public key `key`'s of `message` under `algorithm`. */
    private static function verifies(
        Algorithm $algorithm,
        SharedKey|PublicKey $key,
        string $message,
        #[SensitiveParameter]
        string $signature,
    ): bool {
        return $key instanceof PublicKey && ($algorithm === Algorithm::Ed25519
            ? Ed25519::verifies($key, $message, $signature)
            : openssl_verify($message, $signature, $key->toPem(), OPENSSL_ALGO_SHA256) === 1);
    }
}
