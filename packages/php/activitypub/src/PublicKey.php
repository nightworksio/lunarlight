<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\Crypto\Curve;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\PublicKey as Key;
use Lunarlight\CryptoRustCrypto\Ed25519;
use SensitiveParameter;

/**
 * A public key an actor publishes: what checks a delivery's signature.
 *
 * It is read as `lunarlight-crypto` reads a key. What is checked of a key before OpenSSL or
 * libsodium is asked is what the Rust crate's implementation of the ports checks: an RSA key the
 * crypto package's key says is taken, and an Ed25519 key or signature that a strict check takes.
 */
final readonly class PublicKey
{
    private function __construct(private Key $key) {}

    /**
     * The key the PEM `PUBLIC KEY` or `RSA PUBLIC KEY` block `pem` holds; refused as `bad_key`
     * where it holds none that is read.
     */
    public static function fromPem(#[SensitiveParameter] string $pem): self
    {
        try {
            return new self(Key::fromPem($pem));
        } catch (KeyError) {
            throw new ActivityPubError('bad_key');
        }
    }

    /** The kind of the key, as `lunarlight-crypto` names it: `rsa`, `ed25519`, `ec_p256` or `ec_p384`. */
    public function kind(): string
    {
        return $this->key->kind()->value;
    }

    /** How many bits the key has: an RSA key's modulus, or the size of its curve. */
    public function bits(): int
    {
        return $this->key->bits();
    }

    /**
     * Whether `signature` is this key's of `message`, as a delivery is signed with a key of its
     * kind. An RSA key that is not taken is refused as a signature's `crypto`, as the Rust crate's
     * implementation refuses it.
     */
    public function verifies(string $message, #[SensitiveParameter] string $signature): bool
    {
        $material = $this->key->material();
        switch ($material['kind']) {
            case 'rsa':
                if (!$this->key->takes()) {
                    throw ActivityPubError::signature('crypto', 'the implementation refused the key');
                }

                return $this->checked($message, $signature, OPENSSL_ALGO_SHA256);
            case 'ed25519':
                return Ed25519::verifies($this->key, $message, $signature);
            case 'ml_dsa':
                throw ActivityPubError::signature('algorithm', 'the key is of a kind no delivery is signed with');
            default:
                $curve = $material['curve'];
                $fixed = $curve->signatureFromDer($signature);
                // The signature is checked as the one spelling DER has of it.
                $der = $fixed === null ? null : $curve->signatureToDer($fixed);

                return $der !== null
                    && $this->checked(
                        $message,
                        $der,
                        $curve === Curve::P256 ? OPENSSL_ALGO_SHA256 : OPENSSL_ALGO_SHA384,
                    );
        }
    }

    /** Whether OpenSSL takes `signature` as the key's of `message` over `hash`. */
    private function checked(string $message, #[SensitiveParameter] string $signature, int $hash): bool
    {
        $held = openssl_pkey_get_public($this->key->toPem());
        // A point that is not on its curve signed nothing.
        $holds = $held !== false && openssl_verify($message, $signature, $held, $hash) === 1;
        while (openssl_error_string() !== false) {
            // What OpenSSL noted of a refusal is no one else's to read.
        }

        return $holds;
    }
}
