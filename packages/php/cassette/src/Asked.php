<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use Lunarlight\Problem\Withholder;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A request, as the code that called the client sent it.
 *
 * A cassette that was written elsewhere may not be scrubbed, so its URL and its headers are held
 * in a `SensitiveParameterValue` and read through their methods, as its {@see Body} holds its
 * bytes: dumping a request, `var_export` and a cast to an array among the ways, shows its URL
 * without credentials, a header by its name and the body by its length.
 */
final readonly class Asked
{
    private SensitiveParameterValue $url;

    private SensitiveParameterValue $headers;

    /**
     * @param string $method the method, as HTTP spells it
     * @param string $url the absolute URL as it was sent, without a login or a fragment
     * @param list<array{string, string}> $headers each header that was kept, as its name and its value, in order
     */
    public function __construct(
        #[SensitiveParameter]
        public string $method,
        #[SensitiveParameter]
        string $url,
        #[SensitiveParameter]
        array $headers,
        private Body $body,
    ) {
        $this->url = new SensitiveParameterValue($url);
        $this->headers = new SensitiveParameterValue($headers);
    }

    /** The absolute URL as it was sent, without a login or a fragment. */
    public function url(): string
    {
        /** @var string */
        return $this->url->getValue();
    }

    /** @return list<array{string, string}> each header that was kept, as its name and its value, in order */
    public function headers(): array
    {
        /** @var list<array{string, string}> */
        return $this->headers->getValue();
    }

    public function body(): Body
    {
        return $this->body;
    }

    /** The request in a line, without the credentials in its URL. */
    public function shown(): string
    {
        return "{$this->method} " . Withholder::standard()->withoutCredentials($this->url());
    }

    /** Whether `other` is the same request. */
    public function sameAs(self $other): bool
    {
        return $this->method === $other->method && $this->url() === $other->url()
            && $this->headers() === $other->headers() && $this->body->sameAs($other->body);
    }

    /** @return array{method: string, url: string, headers: list<string>, body: Body} */
    public function __debugInfo(): array
    {
        return [
            'method' => $this->method,
            'url' => Withholder::standard()->withoutCredentials($this->url()),
            'headers' => array_column($this->headers(), 0),
            'body' => $this->body,
        ];
    }
}
