<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * One request, as a value: nothing here sends it, so the caller hands it to its own client and the
 * answer back to the flow that asked for it.
 *
 * Its headers are {@see SecretText}, so a token it carries is not shown where the request is
 * printed, and a dump shows its URL and body by their length alone, since a signed link or what a
 * caller wrote may be in them. The client reads at most {@see Request::$mostBytes} of the answer,
 * and hands over a {@see Response} without its body where the answer is longer.
 */
final readonly class Request
{
    /**
     * The most bytes of a response's body a request reads where nothing says otherwise: 32 MiB,
     * more than any API answers and little enough to hold.
     */
    public const int MOST = 32 << 20;

    /**
     * @param string $method what it does to the resource, in upper case: `GET`, `POST`
     * @param list<array{string, SecretText}> $headers each name and value, in the order they are sent
     */
    public function __construct(
        #[SensitiveParameter]
        public string $method,
        /** The absolute URL. */
        #[SensitiveParameter]
        public string $url,
        #[SensitiveParameter]
        public array $headers = [],
        /** The body, or null where it has none. */
        #[SensitiveParameter]
        public ?string $body = null,
        /** The most bytes of the answer's body that are read. */
        public int $mostBytes = self::MOST,
    ) {}

    /** The value of the header `name`, in any case, where it is sent: the first where it is sent more than once. */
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
     * Whether it may be sent again where it failed in a way that may pass: it is a `GET` or a
     * `HEAD`, which only read. A `POST` may make what it asks for, and sent twice it makes two.
     */
    public function repeats(): bool
    {
        return $this->method === 'GET' || $this->method === 'HEAD';
    }

    /** @return array{method: string, url: string, headers: list<string>, body: string} */
    public function __debugInfo(): array
    {
        return [
            'method' => $this->method,
            'url' => \strlen($this->url) . ' bytes',
            'headers' => array_map(
                static fn(array $header): string => "{$header[0]}: {$header[1]->redacted()}",
                $this->headers,
            ),
            'body' => $this->body === null ? 'none' : \strlen($this->body) . ' bytes',
        ];
    }
}
