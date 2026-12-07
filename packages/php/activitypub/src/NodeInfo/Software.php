<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\NodeInfo;

/** The software a server runs. */
final readonly class Software
{
    public function __construct(
        /** Its name, in lower case as the schema writes it, such as `mastodon`. */
        public string $name,
        public ?string $version = null,
        /** Where its source is, where the server says. */
        public ?string $repository = null,
        /** Its home page, where the server says. */
        public ?string $homepage = null,
    ) {}
}
