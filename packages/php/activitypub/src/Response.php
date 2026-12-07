<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

/** An answer: its status, its headers, and its body, or nothing where it was longer than its request read. */
final readonly class Response
{
    /** @param list<array{string, string}> $headers each a name and a value, in the order they were received */
    public function __construct(
        public int $status,
        public array $headers,
        public ?string $body,
    ) {}

    /** Whether it is a success, `2xx`. */
    public function succeeded(): bool
    {
        return $this->status >= 200 && $this->status < 300;
    }
}
