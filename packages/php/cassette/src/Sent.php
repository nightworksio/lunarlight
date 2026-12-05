<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use Lunarlight\Problem\Withholder;
use SensitiveParameter;

/**
 * A request, as the code under test sent it.
 *
 * Dumping it shows the method and the URL without credentials, a header by its name and the
 * body by its length.
 */
final readonly class Sent
{
    /** The methods that are written in capitals however they are given, as `fetch` writes them. */
    private const array STANDARD = ['DELETE', 'GET', 'HEAD', 'OPTIONS', 'PATCH', 'POST', 'PUT'];

    /** The method, the standard ones in capitals. */
    public string $method;

    /**
     * @param string $url the URL as it was given, which may have a login or a fragment
     * @param list<array{string, string}> $headers each header as its name and its value, in order
     * @param string $body every byte of the body, and none where it has none
     */
    public function __construct(
        #[SensitiveParameter]
        string $method,
        #[SensitiveParameter]
        public string $url,
        #[SensitiveParameter]
        public array $headers = [],
        #[SensitiveParameter]
        public string $body = '',
    ) {
        $upper = strtoupper($method);
        $this->method = \in_array($upper, self::STANDARD, true) ? $upper : $method;
    }

    /** @return array{method: string, url: string, headers: list<string>, body: string} */
    public function __debugInfo(): array
    {
        return [
            'method' => $this->method,
            'url' => Withholder::standard()->withoutCredentials($this->url),
            'headers' => array_column($this->headers, 0),
            'body' => \strlen($this->body) . ' bytes',
        ];
    }
}
