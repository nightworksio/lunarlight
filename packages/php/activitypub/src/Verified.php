<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use SensitiveParameter;

/** A delivery that passed every check: its sender, and its activity. */
final readonly class Verified
{
    public function __construct(
        /** The actor that sent it, which holds the key it is signed with. */
        #[SensitiveParameter]
        public string $actor,
        public Activity $activity,
    ) {}
}
