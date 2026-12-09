<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use JsonSerializable;
use Lunarlight\Secret\HoldsSecret;
use Lunarlight\Secret\Secret;
use Stringable;

/**
 * A secret both sides hold: what an HMAC is keyed with. It is a {@see Secret}, so nothing that
 * prints, dumps or encodes it shows the key.
 */
final readonly class SharedKey implements JsonSerializable, Stringable
{
    use HoldsSecret;

    private function __construct(Secret $secret)
    {
        $this->secret = $secret;
    }

    /**
     * The key whose bytes are `secret`'s, as a webhook's signing secret is written, named after
     * the secret.
     *
     * @throws KeyError as `invalid` where the secret is empty: an HMAC under no key is one anybody
     *                  can make
     */
    public static function of(Secret $secret): self
    {
        return $secret->expose() === '' ? throw new KeyError(Reason::Invalid, $secret->name) : new self($secret);
    }

    /** The key's bytes, still a secret. */
    public function secret(): Secret
    {
        return $this->secret;
    }
}
