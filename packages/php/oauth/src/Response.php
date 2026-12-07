<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use Lunarlight\Http\Headers;
use SensitiveParameter;

/**
 * What a token endpoint or a provider answered, as the caller's client received it.
 *
 * Nothing here sends a request, so the caller hands over what its own client read: the status, the
 * headers in the order they arrived, and the body, or null where it was longer than the request
 * reads ({@see Request::$mostBytes}). A dump shows the body by its length alone, because a service
 * that issues a credential issues it there.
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

    /** The first value of the header `name`, in any case, where it was sent. */
    public function header(string $name): ?string
    {
        return Headers::first($this->headers, $name);
    }

    /**
     * How long its `Retry-After` asks to wait, in seconds, as `lunarlight-http` reads it: the
     * seconds it names, or the time from the response's `Date` to the date it names.
     */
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
