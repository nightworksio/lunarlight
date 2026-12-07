<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use SensitiveParameter;

/** A key, and the actor it is known to be held by. */
final readonly class Owned
{
    public function __construct(
        #[SensitiveParameter]
        public string $keyId,
        /** The actor that holds it. */
        #[SensitiveParameter]
        public string $actor,
        public PublicKey $key,
    ) {}
}
