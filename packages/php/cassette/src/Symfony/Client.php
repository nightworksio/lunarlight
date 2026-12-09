<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Symfony;

use Closure;
use Lunarlight\Bytes\Lists;
use Lunarlight\Cassette\Http;
use Lunarlight\Cassette\Sent;
use Lunarlight\Http\HttpError;
use SensitiveParameter;
use Symfony\Component\HttpClient\MockHttpClient;
use Symfony\Component\HttpClient\Response\MockResponse;
use Symfony\Contracts\HttpClient\HttpClientInterface;
use Symfony\Contracts\HttpClient\ResponseInterface;
use Symfony\Contracts\HttpClient\ResponseStreamInterface;

/**
 * A Symfony HTTP client that asks a {@see Http}: a {@see \Lunarlight\Cassette\Replay}, so that
 * code written against `HttpClientInterface` is answered from a cassette, or a
 * {@see \Lunarlight\Cassette\Recorder}, so that what it asks is recorded.
 *
 * ```php
 * $replay = new Replay(Cassette::fromJson($json));
 * new Orders(new Client($replay))->all();
 * $replay->finish();
 * ```
 *
 * It needs `symfony/http-client`, which the package suggests and does not require: a replay
 * without Symfony needs none of it.
 *
 * Symfony reads the options of a request as it does for a real one, so what is asked is what
 * would have been sent: the address with its query, the headers Symfony adds, such as
 * `Accept`, and the body as its bytes. The answer is Symfony's own response, with the
 * recorded status, headers and body, and it throws for a status from 300 up as any response
 * of Symfony does. A body that was not kept is an empty one.
 *
 * Where nothing answers, the request throws {@see Unreachable} at once, which is Symfony's
 * `TransportException`.
 */
final class Client implements HttpClientInterface
{
    /** How much of a body Symfony's own clients ask for at a time. Any size reads the whole. */
    private const int PIECE = 16372;

    private MockHttpClient $client;

    public function __construct(Http $http)
    {
        $this->client = new MockHttpClient(
            static fn(
                #[SensitiveParameter]
                string $method,
                #[SensitiveParameter]
                string $url,
                #[SensitiveParameter]
                array $options,
            ): MockResponse
                => self::answered($http, $method, $url, $options),
        );
    }

    /** @param array<mixed> $options */
    public function request(
        #[SensitiveParameter]
        string $method,
        #[SensitiveParameter]
        string $url,
        #[SensitiveParameter]
        array $options = [],
    ): ResponseInterface {
        return $this->client->request($method, $url, $options);
    }

    public function stream(
        #[SensitiveParameter]
        ResponseInterface|iterable $responses,
        ?float $timeout = null,
    ): ResponseStreamInterface {
        return $this->client->stream($responses, $timeout);
    }

    /** @param array<mixed> $options */
    public function withOptions(#[SensitiveParameter] array $options): static
    {
        $with = clone $this;
        $with->client = $this->client->withOptions($options);

        return $with;
    }

    /**
     * @param array<mixed> $options the options of a request, as Symfony made them ready
     *
     * @throws Unreachable where nothing answers
     */
    private static function answered(
        Http $http,
        #[SensitiveParameter]
        string $method,
        #[SensitiveParameter]
        string $url,
        #[SensitiveParameter]
        array $options,
    ): MockResponse {
        $headers = [];
        // Symfony holds the headers of each name as a list of the lines they are sent as,
        // `Name: value`, which the casts say to PHPStan.
        // @infection-ignore-all equivalent: Symfony makes it a list
        $names = (array) ($options['normalized_headers'] ?? []);
        foreach ($names as $lines) {
            foreach (/* @infection-ignore-all equivalent: Symfony makes it a list */ (array) $lines as $line) {
                [$name, $value] = explode(':', \is_string($line) ? $line : '', 2);
                $headers[] = [$name, ltrim($value, ' ')];
            }
        }
        try {
            $received = $http->send(new Sent($method, $url, $headers, self::body($options['body'] ?? '')));
        } catch (HttpError $error) {
            throw new Unreachable($error);
        }

        return new MockResponse($received->body() ?? '', [
            'http_code' => $received->status,
            'response_headers' => Lists::map(
                static fn(#[SensitiveParameter] array $header): string => "{$header[0]}: {$header[1]}",
                $received->headers(),
            ),
        ]);
    }

    /** The whole body: Symfony holds it as text, as a stream, or as what gives the next piece of it. */
    private static function body(#[SensitiveParameter] mixed $body): string
    {
        if (\is_resource($body)) {
            $body = stream_get_contents($body);
        }
        $whole = \is_string($body) ? $body : '';
        while ($body instanceof Closure && \is_string($piece = $body(self::PIECE)) && $piece !== '') {
            $whole .= $piece;
        }

        return $whole;
    }
}
