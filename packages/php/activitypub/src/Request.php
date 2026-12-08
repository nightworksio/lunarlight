<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\Http\Headers;
use SensitiveParameter;

/**
 * A request, to be sent as it is: its method, its URL, its headers, its body, and the most bytes
 * of its answer's body to read.
 *
 * Nothing here sends a request. A request reaches a host a stranger named, so send it through a
 * client that reaches only public addresses.
 */
final readonly class Request
{
    /** @param list<array{string, string}> $headers each a name and a value, in the order they are sent */
    public function __construct(
        #[SensitiveParameter]
        public string $method,
        #[SensitiveParameter]
        public string $url,
        #[SensitiveParameter]
        public array $headers,
        #[SensitiveParameter]
        public string $body,
        public int $most,
    ) {}

    /** The request with the header `name` set to `value` alone, after the headers it keeps. */
    public function replacing(string $name, #[SensitiveParameter] string $value): self
    {
        // The headers kept are numbered again where they are spread below.
        $kept = array_filter(
            $this->headers,
            static fn(array $header): bool => strcasecmp($header[0], $name) !== 0,
        );

        return new self($this->method, $this->url, [...$kept, [$name, $value]], $this->body, $this->most);
    }

    /** The first value of the header `name`, where it has one. */
    public function header(string $name): ?string
    {
        return Headers::first($this->headers, $name);
    }

    /**
     * Every value of the header `name` of `headers`, in any case, in the order they were sent.
     *
     * @param list<array{string, string}> $headers
     *
     * @return list<string>
     *
     * @internal
     */
    public static function all(#[SensitiveParameter] array $headers, string $name): array
    {
        $values = [];
        foreach ($headers as [$held, $value]) {
            if (strcasecmp($held, $name) === 0) {
                $values[] = $value;
            }
        }

        return $values;
    }
}
