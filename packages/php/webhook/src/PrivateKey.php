<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\PrivateKey as Key;
use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * A private key, for a scheme that signs with one: an Ed25519 key in PKCS#8, in the PEM block
 * `-----BEGIN PRIVATE KEY-----` writes.
 *
 * It is read when it is made, as the Rust crate reads it, so a key that cannot be read is refused
 * there and not when a delivery is signed. It is a {@see Secret}, so nothing that prints, dumps or
 * serialises it, or what holds it, shows the key.
 */
final readonly class PrivateKey
{
    /** The key, as `lunarlight-crypto` read it. */
    private Key $key;

    /**
     * @param Secret $pem the key, as its PEM
     * @param ?string $id the id the signature covers where the scheme signs one, such as the endpoint
     *                    id of the asymmetric Standard Webhooks
     *
     * @throws KeyError where `pem` is not one PEM block of a private key that can be read, named
     *                  after the secret and never showing it
     */
    public function __construct(public Secret $pem, #[SensitiveParameter] public ?string $id = null)
    {
        $this->key = Key::fromPem($pem);
    }

    /** The PEM, for the signer that needs it and nothing else. */
    public function expose(): string
    {
        return $this->pem->expose();
    }

    /**
     * The key as `lunarlight-crypto` read it, which signs. A key of another kind than Ed25519 is
     * read, and refused when it signs, as the Rust crate refuses it.
     *
     * @internal
     */
    public function key(): Key
    {
        return $this->key;
    }
}
