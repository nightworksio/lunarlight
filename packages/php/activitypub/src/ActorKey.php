<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use SensitiveParameter;

/** A key an actor lists, as its document writes it. */
final readonly class ActorKey
{
    public function __construct(
        #[SensitiveParameter]
        public string $id,
        #[SensitiveParameter]
        public ?string $owner,
        #[SensitiveParameter]
        public string $pem,
    ) {}

    /** The public key its PEM holds. */
    public function publicKey(): PublicKey
    {
        return PublicKey::fromPem($this->pem);
    }
}
