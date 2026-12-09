<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use InvalidArgumentException;

/** A VAPID key, contact or token that is refused, and why, as Rust's `VapidError` says it. */
final class VapidError extends InvalidArgumentException
{
    /** The reason's name, in `snake_case`, the word a vector expects. */
    public readonly string $kind;

    public function __construct(public readonly VapidReason $reason)
    {
        $this->kind = $reason->value;
        parent::__construct(match ($reason) {
            VapidReason::Curve => 'the key is not an EC key on P-256, which ES256 signs with',
            VapidReason::Unpaired => 'the key carries no public half beside it; give it as a JWK, as the base64url '
                . 'pair, or as PEM written with its public point',
            VapidReason::Subject => 'the contact is not a mailto: address or an https: address of at most '
                . Vapid::MOST_SUBJECT_BYTES . ' bytes',
            VapidReason::Audience => 'the push service is not named by an https origin of at most '
                . Vapid::MOST_AUDIENCE_BYTES . ' bytes',
            VapidReason::Lifetime => 'a token is good for at least a second and at most '
                . intdiv(Vapid::MOST_LIFETIME, 3600) . ' hours',
        });
    }
}
