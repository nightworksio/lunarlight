<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use RuntimeException;

/** A token that is refused, and why. It never quotes the token. */
final class JwsError extends RuntimeException
{
    /** The reason's name, in `snake_case`, the word a vector expects. */
    public readonly string $kind;

    public function __construct(public readonly JwsReason $reason)
    {
        $this->kind = $reason->value;
        parent::__construct(match ($reason) {
            JwsReason::Malformed => 'the token is not a JWS in its compact form',
            JwsReason::Algorithm => 'the token is signed with an algorithm that is not accepted, or asks for '
                . 'an extension that is not understood',
            JwsReason::UnknownKey => 'the token names a key that is not among the keys given',
            JwsReason::UnfitKey => 'the key the token names is not one for the algorithm it is signed with',
            JwsReason::UnusableKey => 'the key the token names cannot be read or is refused; check the keys '
                . 'that were given',
            JwsReason::WrongSignature => "the token's signature is not its key's",
        });
    }
}
