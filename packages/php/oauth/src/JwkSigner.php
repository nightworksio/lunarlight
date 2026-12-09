<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use InvalidArgumentException;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\CryptoRustCrypto\Ed25519;
use Lunarlight\Secret\Secret;
use OpenSSLAsymmetricKey;
use SensitiveParameter;

/**
 * A {@see Signer} with a private key or a shared secret written as a JWK (RFC 7517, RFC 8037),
 * signing with what PHP has: `hash_hmac` for HMAC, OpenSSL for RSA and ECDSA, and sodium for
 * Ed25519.
 *
 * The JWK is read as `lunarlight-crypto` reads it, once, when the signer is made, and its key is
 * held as a secret, which never prints.
 */
final readonly class JwkSigner implements Signer
{
    private function __construct(
        private KeyKind $kind,
        private SharedKey|PrivateKey $key,
        private ?PublicKey $public,
    ) {}

    /**
     * The signer with the key `jwk`, a JWK's JSON.
     *
     * @throws KeyError where it is not a JWK that can be read, named after the secret
     * @throws InvalidArgumentException where it is a public key, which signs nothing
     */
    public static function of(Secret $jwk): self
    {
        $read = Jwk::readSecret($jwk);

        return new self(
            $read->kind(),
            $read->signing() ?? throw new InvalidArgumentException('the JWK is a public key, which signs nothing'),
            $read->public(),
        );
    }

    public function sign(Algorithm $algorithm, #[SensitiveParameter] string $input): string
    {
        $key = $this->key;
        // The kind of the key alone decides, as the Rust signer's: its `alg` and `use` are what a
        // verifier asks of a key it found, and this key is the caller's own.
        if (!$algorithm->fits($this->kind)) {
            throw Unsigned::wrongKey($algorithm);
        }
        $hash = $algorithm->hash();
        if ($key instanceof SharedKey) {
            return hash_hmac($hash, $input, $key->secret()->expose(), true);
        }

        return match ($algorithm) {
            Algorithm::Ed25519 => $this->ed25519($key, $input),
            Algorithm::EcdsaP256Sha256, Algorithm::EcdsaP384Sha384 => $this->ecdsa($algorithm, $hash, $key, $input),
            default => self::rsa($algorithm, $hash, $key, $input),
        };
    }

    /**
     * The key OpenSSL signs with, from the PKCS#8 the key is held as.
     *
     * @throws Unsigned
     */
    private static function openssl(PrivateKey $key): OpenSSLAsymmetricKey
    {
        $made = openssl_pkey_get_private($key->toPem()->expose());

        return $made === false ? throw Unsigned::refused() : $made;
    }

    /** @throws Unsigned */
    private static function rsa(
        Algorithm $algorithm,
        #[SensitiveParameter]
        string $hash,
        PrivateKey $key,
        #[SensitiveParameter]
        string $input,
    ): string {
        $made = self::openssl($key);
        $bits = self::bits($made);
        // RFC 7518 asks for 2048 bits at least, in section 3.3, and the Rust crate signs with
        // 4096 at most.
        if ($bits < 2048 || $bits > 4096) {
            throw Unsigned::refused();
        }
        $signature = '';
        $pkcs1 = \in_array(
            $algorithm,
            [Algorithm::RsaPkcs1Sha256, Algorithm::RsaPkcs1Sha384, Algorithm::RsaPkcs1Sha512],
            true,
        );
        $signed = $pkcs1
            ? openssl_sign($input, $signature, $made, $hash)
            : openssl_private_encrypt(
                self::pss($hash, $input, $bits),
                $signature,
                $made,
                OPENSSL_NO_PADDING,
            );

        return $signed && \is_string($signature) ? $signature : throw Unsigned::refused();
    }

    /** How many bits the modulus of the RSA key `key` has. */
    private static function bits(OpenSSLAsymmetricKey $key): int
    {
        $details = openssl_pkey_get_details($key);
        $bits = \is_array($details) ? $details['bits'] ?? 0 : 0;

        return \is_int($bits) ? $bits : 0;
    }

    /**
     * The encoded message of RSASSA-PSS (RFC 8017, section 9.1.1) for a key whose modulus has
     * `bits` bits, with MGF1 over the same hash and a salt as long as the hash, as RFC 7518 asks in
     * section 3.5, as wide as the modulus, which is how OpenSSL takes it.
     *
     * The message has a bit fewer than the modulus, so that it is a number below it: its bytes are
     * those that bits less one fill, and the bits of the first above those are cleared. Where the
     * modulus has one bit past whole bytes, the message is a byte shorter, and a zero leads it.
     */
    private static function pss(
        #[SensitiveParameter]
        string $hash,
        #[SensitiveParameter]
        string $input,
        int $bits,
    ): string {
        $length = intdiv($bits + 6, 8);
        $digest = hash($hash, $input, true);
        $salt = random_bytes(\strlen($digest));
        $h = hash($hash, str_repeat("\0", 8) . $digest . $salt, true);
        $db = str_repeat("\0", $length - 2 * \strlen($digest) - 2) . "\x01" . $salt;
        $mask = '';
        for ($counter = 0; \strlen($mask) < \strlen($db); ++$counter) {
            $mask .= hash($hash, $h . pack('N', $counter), true);
        }
        $masked = $db ^ substr($mask, 0, \strlen($db));
        $masked[0] = \chr(\ord($masked[0]) & 0xFF >> 8 * $length - $bits + 1);

        return str_pad($masked . $h . "\xbc", intdiv($bits + 7, 8), "\0", STR_PAD_LEFT);
    }

    /** @throws Unsigned */
    private function ecdsa(
        Algorithm $algorithm,
        #[SensitiveParameter]
        string $hash,
        PrivateKey $key,
        #[SensitiveParameter]
        string $input,
    ): string {
        $der = '';
        // A signature OpenSSL could not make is none, which the check below refuses as it refuses
        // one made with a public half that is not the key's own.
        openssl_sign($input, $der, self::openssl($key), $hash);
        $der = \is_string($der) ? $der : '';
        // A key whose public half is not its own is refused, as it would sign what no one checks:
        // OpenSSL takes the halves as they are given.
        $public = $this->public === null ? false : openssl_pkey_get_public($this->public->toPem());
        $curve = $algorithm->key()->curve();
        if ($public === false || $curve === null || openssl_verify($input, $der, $public, $hash) !== 1) {
            throw Unsigned::refused();
        }

        return $curve->signatureFromDer($der) ?? throw Unsigned::refused();
    }

    /** @throws Unsigned */
    private function ed25519(PrivateKey $key, #[SensitiveParameter] string $input): string
    {
        $signature = Ed25519::signed($key, $input);
        // A key whose public half is not its own is refused, as it would sign what no one checks.
        if ($signature === null || $this->public === null || !Ed25519::verifies($this->public, $input, $signature)) {
            throw Unsigned::refused();
        }

        return $signature;
    }
}
