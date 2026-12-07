<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * A request to send, as a value: nothing here sends it, so the caller hands it to its own client
 * and the answer back to the flow that asked for it.
 *
 * Its headers are {@see SecretText}, so the token it carries is not shown where the request is
 * printed, and a dump shows its URL and body by their length alone, since an issue's title or a
 * signed link may be in them. The client reads at most {@see Request::$mostBytes} of the answer,
 * and hands over a {@see \Lunarlight\Http\Response} without its body where the answer is longer.
 */
final readonly class Request
{
    /**
     * @param 'GET'|'POST' $method
     * @param list<array{string, SecretText}> $headers each name and value, in the order they are sent
     *
     * @internal
     */
    public function __construct(
        #[SensitiveParameter]
        public string $method,
        #[SensitiveParameter]
        public string $url,
        #[SensitiveParameter]
        public array $headers,
        /** The body, JSON, or null where it has none. */
        #[SensitiveParameter]
        public ?string $body,
        /** The most bytes of the answer that are read. */
        public int $mostBytes,
    ) {}

    /** The value of the header `name`, in any case, where it is sent. */
    public function header(string $name): ?SecretText
    {
        foreach ($this->headers as [$held, $value]) {
            if (strcasecmp($held, $name) === 0) {
                return $value;
            }
        }

        return null;
    }

    /**
     * Whether it may be sent again where it failed in a way that may pass: it is a `GET`, which only
     * reads. A `POST` opens an item, and sent twice it opens two.
     */
    public function repeats(): bool
    {
        return $this->method === 'GET';
    }

    /** @return array{method: string, url: string, headers: list<string>, body: string} */
    public function __debugInfo(): array
    {
        return [
            'method' => $this->method,
            'url' => \strlen($this->url) . ' bytes',
            'headers' => array_map(static fn(array $header): string => "{$header[0]}: {$header[1]->redacted()}", $this->headers),
            'body' => $this->body === null ? 'none' : \strlen($this->body) . ' bytes',
        ];
    }
}
