<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Closure;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey as Key;
use Lunarlight\CryptoRustCrypto\Ed25519;
use Lunarlight\Secret\Secret;
use OpenSSLAsymmetricKey;
use SensitiveParameter;

/**
 * A private key a delivery is signed with: an RSA key, an Ed25519 key, or an EC key on P-256 or
 * P-384, read as `lunarlight-crypto` reads a key.
 *
 * It holds the key itself, so it shows only its kind: a dump, a log or a trace of it prints
 * nothing of the key.
 */
final class SigningKey
{
    /** @param ?OpenSSLAsymmetricKey $opened the key as OpenSSL signs with it, where it is not an Ed25519 key */
    private function __construct(
        private readonly PrivateKey $key,
        #[SensitiveParameter]
        private readonly ?OpenSSLAsymmetricKey $opened,
    ) {}

    /**
     * The key the PEM `pem` holds: a PKCS #8 `PRIVATE KEY`, an RSA key's PKCS #1
     * `RSA PRIVATE KEY`, or an EC key's `EC PRIVATE KEY` (RFC 5915). One that is none is refused
     * as `bad_key`, and an RSA key that is not taken as a signature's `crypto`.
     */
    public static function fromPem(Secret $pem): self
    {
        try {
            return self::of(PrivateKey::fromPem($pem));
        } catch (KeyError) {
            throw new ActivityPubError('bad_key');
        }
    }

    /**
     * The private key the JWK `jwk` holds (RFC 7517): an RSA key, an Ed25519 key (RFC 8037), or
     * an EC key on P-256 or P-384. One that is none is refused as `bad_key`, and an RSA key that is
     * not taken as a signature's `crypto`.
     */
    public static function fromJwk(Secret $jwk): self
    {
        try {
            return self::of(Jwk::readSecret($jwk)->private() ?? throw new ActivityPubError('bad_key'));
        } catch (KeyError) {
            throw new ActivityPubError('bad_key');
        }
    }

    /** Its kind, as `lunarlight-crypto` names it: `rsa`, `ed25519`, `ec_p256` or `ec_p384`. */
    public function kind(): string
    {
        return $this->key->kind()->value;
    }

    /**
     * Its signature of `message`, as the `Signature` header carries it: an ECDSA one as DER.
     *
     * @internal
     */
    public function sign(string $message): string
    {
        $opened = $this->opened;
        if ($opened === null) {
            return Ed25519::signed($this->key, $message) ?? self::refused();
        }
        $hash = $this->key->kind() === KeyKind::EcP384 ? OPENSSL_ALGO_SHA384 : OPENSSL_ALGO_SHA256;

        return self::quietly(static function () use ($message, $opened, $hash): ?string {
            // A signature is written only where one is made.
            openssl_sign($message, $signature, $opened, $hash);

            return \is_string($signature) ? $signature : null;
        }) ?? self::refused();
    }

    /** @return array{kind: string} */
    public function __debugInfo(): array
    {
        return ['kind' => $this->kind()];
    }

    /**
     * It holds the key itself, so there is no serialised signing key: the PEM or the JWK it was
     * read from is kept where it has to be kept.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new ActivityPubError('bad_key');
    }

    /**
     * Nor is one made from a serialised text, which could hold anything at all.
     *
     * @param array<mixed> $data
     */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new ActivityPubError('bad_key');
    }

    /**
     * The signing key `key` is: an Ed25519 key as it is, and another as OpenSSL opens it. An RSA
     * key is taken where its public half is, as {@see Key::takes()} says, as the Rust crate's
     * implementation signs only with such a key.
     *
     * @throws KeyError where the numbers of an RSA key are no key's
     */
    private static function of(PrivateKey $key): self
    {
        $kind = $key->kind();
        if ($kind === KeyKind::Ed25519) {
            return new self($key, null);
        }
        $opened = self::quietly(
            static fn(): OpenSSLAsymmetricKey|false => openssl_pkey_get_private($key->toPem()->expose()),
        );
        if ($opened === false) {
            throw new ActivityPubError('bad_key');
        }
        if ($kind === KeyKind::Rsa && !self::taken($opened)) {
            self::refused();
        }

        return new self($key, $opened);
    }

    /**
     * Whether the public half of the RSA key `opened` is one that is taken.
     *
     * @throws KeyError where its numbers are no key's
     */
    private static function taken(#[SensitiveParameter] OpenSSLAsymmetricKey $opened): bool
    {
        $numbers = openssl_pkey_get_details($opened)['rsa'] ?? null;
        $modulus = \is_array($numbers) ? $numbers['n'] ?? '' : '';
        $exponent = \is_array($numbers) ? $numbers['e'] ?? '' : '';

        return Key::rsa(\is_string($modulus) ? $modulus : '', \is_string($exponent) ? $exponent : '')->takes();
    }

    /**
     * What `run`, a call to OpenSSL, gives, with what OpenSSL noted while it ran dropped: a note
     * is of the key, and no one else's to read.
     *
     * @template T
     *
     * @param Closure(): T $run
     *
     * @return T
     */
    private static function quietly(Closure $run): mixed
    {
        try {
            return $run();
        } finally {
            while (openssl_error_string() !== false) {
                // Each call takes one note off the queue.
            }
        }
    }

    /** Refuses the key as the implementation does, the one way a key it signs with is refused. */
    private static function refused(): never
    {
        throw ActivityPubError::signature('crypto', 'the implementation refused the key');
    }
}
