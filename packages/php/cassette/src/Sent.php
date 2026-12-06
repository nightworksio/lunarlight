<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use Lunarlight\Problem\Withholder;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A request, as the code under test sent it.
 *
 * Its URL may carry a login and its headers and body a credential, so each is held in a
 * `SensitiveParameterValue` and read through its method: dumping a request, `var_export` and a
 * cast to an array among the ways, shows the method and the URL without credentials, a header
 * by its name and the body by its length.
 */
final readonly class Sent
{
    /** The methods that are written in capitals however they are given, as `fetch` writes them. */
    private const array STANDARD = ['DELETE', 'GET', 'HEAD', 'OPTIONS', 'PATCH', 'POST', 'PUT'];

    /** The method, the standard ones in capitals. */
    public string $method;

    private SensitiveParameterValue $url;

    private SensitiveParameterValue $headers;

    private SensitiveParameterValue $body;

    /**
     * @param string $url the URL as it was given, which may have a login or a fragment
     * @param list<array{string, string}> $headers each header as its name and its value, in order
     * @param string $body every byte of the body, and none where it has none
     */
    public function __construct(
        #[SensitiveParameter]
        string $method,
        #[SensitiveParameter]
        string $url,
        #[SensitiveParameter]
        array $headers = [],
        #[SensitiveParameter]
        string $body = '',
    ) {
        $upper = strtoupper($method);
        $this->method = \in_array($upper, self::STANDARD, true) ? $upper : $method;
        $this->url = new SensitiveParameterValue($url);
        $this->headers = new SensitiveParameterValue($headers);
        $this->body = new SensitiveParameterValue($body);
    }

    /** The URL as it was given, which may have a login or a fragment. */
    public function url(): string
    {
        /** @var string */
        return $this->url->getValue();
    }

    /** @return list<array{string, string}> each header as its name and its value, in order */
    public function headers(): array
    {
        /** @var list<array{string, string}> */
        return $this->headers->getValue();
    }

    /** Every byte of the body, and none where it has none. */
    public function body(): string
    {
        /** @var string */
        return $this->body->getValue();
    }

    /** @return array{method: string, url: string, headers: list<string>, body: string} */
    public function __debugInfo(): array
    {
        return [
            'method' => $this->method,
            'url' => Withholder::standard()->withoutCredentials($this->url()),
            'headers' => array_column($this->headers(), 0),
            'body' => \strlen($this->body()) . ' bytes',
        ];
    }
}
