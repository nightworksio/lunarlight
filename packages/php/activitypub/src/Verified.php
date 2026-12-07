<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

/** A delivery that passed every check: its sender, and its activity. */
final readonly class Verified
{
    public function __construct(
        /** The actor that sent it, which holds the key it is signed with. */
        public string $actor,
        public Activity $activity,
    ) {}
}
