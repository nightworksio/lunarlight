<?php

declare(strict_types=1);

namespace Lunarlight\Gateway;

use SensitiveParameter;

/**
 * What the request for a connection came to, as the caller's client received it: the status, the
 * headers in the order they arrived, and the body, or null where it was longer than the request
 * reads ({@see Request::$mostBytes}). A dump shows the body by its length alone, because the
 * address it names holds a ticket to a connection.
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
        foreach ($this->headers as [$named, $value]) {
            if (strcasecmp($named, $name) === 0) {
                return $value;
            }
        }

        return null;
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
