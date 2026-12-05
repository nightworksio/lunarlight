<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use SensitiveParameter;

/**
 * A response, as the client handed it to the code that called it.
 *
 * Dumping it shows a header by its name and the body by its length.
 */
final readonly class Answered
{
    /** @param list<array{string, string}> $headers each header that was kept, as its name and its value, in order */
    public function __construct(
        public int $status,
        #[SensitiveParameter]
        public array $headers,
        public Body $body,
    ) {}

    /** Whether `other` is the same response. */
    public function sameAs(self $other): bool
    {
        return $this->status === $other->status && $this->headers === $other->headers
            && $this->body->sameAs($other->body);
    }

    /** @return array{status: int, headers: list<string>, body: Body} */
    public function __debugInfo(): array
    {
        return ['status' => $this->status, 'headers' => array_column($this->headers, 0), 'body' => $this->body];
    }
}
