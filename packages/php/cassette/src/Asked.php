<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use Lunarlight\Problem\Withholder;
use SensitiveParameter;

/**
 * A request, as the code that called the client sent it.
 *
 * Dumping it shows its URL without credentials, a header by its name and the body by its length:
 * a cassette that was written elsewhere may not be scrubbed.
 */
final readonly class Asked
{
    /**
     * @param string $method the method, as HTTP spells it
     * @param string $url the absolute URL as it was sent, without a login or a fragment
     * @param list<array{string, string}> $headers each header that was kept, as its name and its value, in order
     */
    public function __construct(
        #[SensitiveParameter]
        public string $method,
        #[SensitiveParameter]
        public string $url,
        #[SensitiveParameter]
        public array $headers,
        public Body $body,
    ) {}

    /** The request in a line, without the credentials in its URL. */
    public function shown(): string
    {
        return "{$this->method} " . Withholder::standard()->withoutCredentials($this->url);
    }

    /** Whether `other` is the same request. */
    public function sameAs(self $other): bool
    {
        return $this->method === $other->method && $this->url === $other->url && $this->headers === $other->headers
            && $this->body->sameAs($other->body);
    }

    /** @return array{method: string, url: string, headers: list<string>, body: Body} */
    public function __debugInfo(): array
    {
        return [
            'method' => $this->method,
            'url' => Withholder::standard()->withoutCredentials($this->url),
            'headers' => array_column($this->headers, 0),
            'body' => $this->body,
        ];
    }
}
