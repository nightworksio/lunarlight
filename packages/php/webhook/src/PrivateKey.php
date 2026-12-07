<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * A private key, for a scheme that signs with one: an Ed25519 key in PKCS#8, in the PEM block
 * `-----BEGIN PRIVATE KEY-----` writes.
 *
 * It is a {@see Secret}, so nothing that prints, dumps or serialises it, or what holds it, shows
 * the key.
 */
final readonly class PrivateKey
{
    /**
     * @param Secret $pem the key, as its PEM
     * @param ?string $id the id the signature covers where the scheme signs one, such as the endpoint
     *                    id of the asymmetric Standard Webhooks
     */
    public function __construct(public Secret $pem, #[SensitiveParameter] public ?string $id = null) {}

    /** The PEM, for the signer that needs it and nothing else. */
    public function expose(): string
    {
        return $this->pem->expose();
    }
}
