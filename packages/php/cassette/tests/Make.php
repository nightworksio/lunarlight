<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use DateTimeInterface;
use Lunarlight\Cassette\Answered;
use Lunarlight\Cassette\Asked;
use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Exchange;
use Lunarlight\Http\Unanswered;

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

    /**
     * Everything `value` holds, its values exposed, so that two can be compared. A comparison of
     * the objects themselves sees none of what they hold out of sight, and calls any two equal.
     */
    public static function exposed(Cassette|Exchange|Asked|Answered|Body|Unanswered $value): mixed
    {
        return match (true) {
            $value instanceof Cassette => [
                'recordedAt' => $value->recordedAt?->format(DateTimeInterface::RFC3339_EXTENDED),
                'exchanges' => array_map(self::exposed(...), $value->exchanges),
            ],
            $value instanceof Exchange => [
                'request' => self::exposed($value->request),
                'answer' => self::exposed($value->answer),
                'latencyMs' => $value->latencyMs,
            ],
            $value instanceof Asked => [
                'method' => $value->method,
                'url' => $value->url(),
                'headers' => $value->headers(),
                'body' => self::exposed($value->body()),
            ],
            $value instanceof Answered => [
                'status' => $value->status,
                'headers' => $value->headers(),
                'body' => self::exposed($value->body()),
            ],
            $value instanceof Body => [
                'bytes' => $value->bytes(),
                'scrubbed' => $value->scrubbed,
                'omitted' => $value->omitted,
            ],
            default => $value,
        };
    }
}
