<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use SensitiveParameter;

/**
 * A delivery to an inbox, as it was received: its method and its path and query as they were sent,
 * its headers, and its body before anything reads it.
 */
final readonly class Delivery
{
    /** @param list<array{string, string}> $headers each a name and a value, in the order they were received */
    public function __construct(
        #[SensitiveParameter]
        public string $method,
        #[SensitiveParameter]
        public string $path,
        #[SensitiveParameter]
        public array $headers,
        #[SensitiveParameter]
        public string $body,
    ) {}
}
