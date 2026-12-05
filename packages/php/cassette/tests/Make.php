<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Lunarlight\Cassette\Answered;
use Lunarlight\Cassette\Asked;
use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Exchange;

/** What the tests of more than one part share. */
final class Make
{
    /**
     * A GET of `url`, without a body.
     *
     * @param list<array{string, string}> $headers
     */
    public static function asked(string $url, array $headers = [], ?Body $body = null): Asked
    {
        return new Asked('GET', $url, $headers, $body ?? Body::of(''));
    }

    /**
     * A response of `status` with `body`.
     *
     * @param list<array{string, string}> $headers
     */
    public static function answered(int $status, string $body, array $headers = []): Answered
    {
        return new Answered($status, $headers, Body::of($body));
    }

    public static function exchange(Asked $request, Answered $response): Exchange
    {
        return new Exchange($request, $response);
    }

    /**
     * `lines`, each a header written as `Name: value`.
     *
     * @return list<array{string, string}>
     */
    public static function headers(string ...$lines): array
    {
        return array_values(array_map(static fn(string $line): array => explode(': ', $line, 2) + ['', ''], $lines));
    }
}
