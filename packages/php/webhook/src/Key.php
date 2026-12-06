<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * One key, as the vendor shows it: a signing secret, a public key, or a token both sides
 * know.
 *
 * It is written here exactly as it was copied from the vendor. Each {@see Scheme} knows how
 * its vendor writes keys, so nobody has to remember which of them is base64 after a prefix.
 * It is a {@see Secret}, as the Rust crate's key is one, so nothing that prints, dumps or
 * serialises a key, or what holds one, shows it.
 */
final readonly class Key
{
    /**
     * @param Secret $secret the key itself
     * @param ?string $id what the vendor tells the key apart by. Two schemes have one: the id of
     *                    a Twilio shared key, and the endpoint id of the asymmetric Standard
     *                    Webhooks, which its signature covers.
     */
    public function __construct(public Secret $secret, #[SensitiveParameter] public ?string $id = null) {}

    /** The key itself, for the check that needs its bytes and nothing else. */
    public function expose(): string
    {
        return $this->secret->expose();
    }
}
