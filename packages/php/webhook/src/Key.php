<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * One key, as the vendor shows it: a signing secret, a public key, or a token both sides
 * know.
 *
 * It is written here exactly as it was copied from the vendor. Each {@see Scheme} knows how
 * its vendor writes keys, so nobody has to remember which of them is base64 after a prefix.
 * Nothing shows it.
 */
final readonly class Key
{
    private SensitiveParameterValue $secret;

    /**
     * @param ?string $id what the vendor tells the key apart by. Two schemes have one: the id of
     *                    a Twilio shared key, and the endpoint id of the asymmetric Standard
     *                    Webhooks, which its signature covers.
     */
    public function __construct(#[SensitiveParameter] string $secret, #[SensitiveParameter] public ?string $id = null)
    {
        $this->secret = new SensitiveParameterValue($secret);
    }

    /** The key itself. */
    public function expose(): string
    {
        $secret = $this->secret->getValue();
        \assert(\is_string($secret));

        return $secret;
    }
}
