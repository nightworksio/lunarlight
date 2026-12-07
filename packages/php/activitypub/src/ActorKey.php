<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

/** A key an actor lists, as its document writes it. */
final readonly class ActorKey
{
    public function __construct(public string $id, public ?string $owner, public string $pem) {}

    /** The public key its PEM holds. */
    public function publicKey(): PublicKey
    {
        return PublicKey::fromPem($this->pem);
    }
}
