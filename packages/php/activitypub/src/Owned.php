<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

/** A key, and the actor it is known to be held by. */
final readonly class Owned
{
    public function __construct(
        public string $keyId,
        /** The actor that holds it. */
        public string $actor,
        public PublicKey $key,
    ) {}
}
