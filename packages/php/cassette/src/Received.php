<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use SensitiveParameter;

/**
 * A response, as the client of the code under test hands it on.
 *
 * Dumping it shows a header by its name and the body by its length.
 */
final readonly class Received
{
    /**
     * @param list<array{string, string}> $headers each header as its name and its value, in order
     * @param ?string $body every byte of the body, or null where the client did not keep it: it
     *                      was longer than the client reads
     */
    public function __construct(
        public int $status,
        #[SensitiveParameter]
        public array $headers = [],
        #[SensitiveParameter]
        public ?string $body = '',
    ) {}

    /** @return array{status: int, headers: list<string>, body: string} */
    public function __debugInfo(): array
    {
        return [
            'status' => $this->status,
            'headers' => array_column($this->headers, 0),
            'body' => $this->body === null ? 'not kept' : \strlen($this->body) . ' bytes',
        ];
    }
}
