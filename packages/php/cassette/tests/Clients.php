<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Lunarlight\Cassette\Http;
use Lunarlight\Cassette\Psr18;
use Lunarlight\Cassette\Sent;
use Lunarlight\Cassette\Symfony;
use Lunarlight\Http\HttpError;
use Nyholm\Psr7\Factory\Psr17Factory;
use Nyholm\Psr7\Request;

/** A request asked through each client a replay is adapted to, as the code under test asks it. */
final class Clients
{
    /**
     * Whether a client can say `request` as it is written: PSR-7 and Symfony both write an
     * address and a header their own way, and what they would change is another request.
     */
    public static function says(Sent $request): bool
    {
        $parts = parse_url($request->url());
        $plain = static fn(string $text): bool => preg_match('/\A[\x21-\x7E]*\z/', $text) === 1;

        return \is_array($parts)
            && \in_array($parts['scheme'] ?? '', ['http', 'https'], true)
            && ($parts['host'] ?? '') === strtolower($parts['host'] ?? '')
            && !isset($parts['port'], $parts['user'], $parts['fragment'])
            && ($parts['path'] ?? '') !== ''
            && $plain($request->url())
            && preg_match('/\A[A-Z]+\z/', $request->method) === 1
            && array_all(
                $request->headers(),
                static fn(array $header): bool => preg_match('/\A[A-Za-z0-9-]+\z/', $header[0]) === 1
                && preg_match('/\A[\x21-\x7E]([\x20-\x7E]*[\x21-\x7E])?\z/', $header[1]) === 1
                && !\in_array(strtolower($header[0]), ['host', 'content-length', 'transfer-encoding'], true),
            );
    }

    /**
     * The values of each header under one name, as a client is handed them: a name is the
     * same in any case, and a client keeps one spelling of it.
     *
     * @return array<string, list<string>>
     */
    private static function headers(Sent $request): array
    {
        $headers = $spelled = [];
        foreach ($request->headers() as [$name, $value]) {
            $spelled[strtolower($name)] ??= $name;
            $headers[$spelled[strtolower($name)]][] = $value;
        }

        return $headers;
    }

    /**
     * @return array{status: int, body: string}
     *
     * @throws HttpError
     */
    public static function psr18(Http $http, Sent $request): array
    {
        $factory = new Psr17Factory();
        $headers = self::headers($request);
        try {
            $response = new Psr18\Client($http, $factory, $factory)
                ->sendRequest(new Request($request->method, $request->url(), $headers, $request->body()));
        } catch (Psr18\Unreachable $unreachable) {
            throw new HttpError($unreachable->kind, $request->url(), $unreachable->getMessage());
        }

        return ['status' => $response->getStatusCode(), 'body' => (string) $response->getBody()];
    }

    /**
     * @return array{status: int, body: string}
     *
     * @throws HttpError
     */
    public static function symfony(Http $http, Sent $request): array
    {
        $headers = self::headers($request);
        try {
            $response = new Symfony\Client($http)
                ->request($request->method, $request->url(), ['headers' => $headers, 'body' => $request->body()]);

            return ['status' => $response->getStatusCode(), 'body' => $response->getContent(false)];
        } catch (Symfony\Unreachable $unreachable) {
            throw new HttpError($unreachable->kind, $request->url(), $unreachable->getMessage());
        }
    }
}
