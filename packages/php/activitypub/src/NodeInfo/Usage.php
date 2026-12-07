<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\NodeInfo;

/** How many use a server, as far as it says. */
final readonly class Usage
{
    public function __construct(
        public ?int $users = null,
        /** Its users active in the last six months. */
        public ?int $activeHalfYear = null,
        /** Its users active in the last month. */
        public ?int $activeMonth = null,
        /** The posts made on it. */
        public ?int $localPosts = null,
    ) {}
}
