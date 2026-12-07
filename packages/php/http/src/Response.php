<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;

/**
 * What a request came to, as the caller's client received it: the status, the headers in the
 * order they arrived, and the body, or null where it was longer than the client reads.
 *
 * Nothing here sends a request, so a package that asks a service hands the caller a request and
 * takes this back. A dump shows the headers by their count and the body by its length alone,
 * because a service that issues a credential issues it there.
 */
final readonly class Response
{
    /**
     * @param list<array{string, string}> $headers each name and value, in the order they arrived
     */
    public function __construct(
        public int $status,
        #[SensitiveParameter]
        public array $headers,
        #[SensitiveParameter]
        public ?string $body,
    ) {}

    /** Whether the status is a success, `2xx`. */
    public function succeeded(): bool
    {
        return $this->status >= 200 && $this->status < 300;
    }

    /** The first value of the header `name`, in any case, where it was sent: {@see Headers::first()}. */
    public function header(string $name): ?string
    {
        return Headers::first($this->headers, $name);
    }

    /** How long its `Retry-After` asks to wait, in seconds: {@see Headers::retryAfter()}. */
    public function retryAfter(): ?float
    {
        return Headers::retryAfter($this->headers);
    }

    /** @return array{status: int, headers: int, body: string} */
    public function __debugInfo(): array
    {
        return [
            'status' => $this->status,
            'headers' => \count($this->headers),
            'body' => $this->body === null ? 'longer than was read' : \strlen($this->body) . ' bytes',
        ];
    }
}
