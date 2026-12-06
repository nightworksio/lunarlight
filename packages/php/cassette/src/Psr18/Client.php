<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Psr18;

use Lunarlight\Cassette\Http;
use Lunarlight\Cassette\Sent;
use Lunarlight\Cassette\Unanswered;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseFactoryInterface;
use Psr\Http\Message\ResponseInterface;
use Psr\Http\Message\StreamFactoryInterface;

/**
 * A PSR-18 client that asks a {@see Http}: a {@see \Lunarlight\Cassette\Replay}, so that code
 * written against PSR-18 is answered from a cassette, or a
 * {@see \Lunarlight\Cassette\Recorder}, so that what it asks is recorded.
 *
 * ```php
 * $replay = new Replay(Cassette::fromJson($json));
 * $client = new Client($replay, new Psr17Factory(), new Psr17Factory());
 * new Orders($client)->all();
 * $replay->finish();
 * ```
 *
 * It needs `psr/http-client` and the factories of a PSR-7 implementation, which the
 * package suggests and does not require: a replay without PSR-18 needs neither.
 *
 * A request is asked as PSR-7 holds it: its method, its address as text, each value of each
 * header under the name the request gives it, and its whole body. A PSR-7 request names the
 * host in a `Host` header of its own, which a cassette matches only where it is told to.
 */
final readonly class Client implements ClientInterface
{
    public function __construct(
        private Http $http,
        private ResponseFactoryInterface $responses,
        private StreamFactoryInterface $streams,
    ) {}

    /**
     * What the cassette answers. A body that was not kept is an empty one.
     *
     * @throws Unreachable where nothing answers, as PSR-18 says a failure of the network
     */
    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        $headers = [];
        foreach ($request->getHeaders() as $name => $values) {
            foreach ($values as $value) {
                $headers[] = [(string) $name, $value];
            }
        }
        try {
            $received = $this->http->send(
                new Sent($request->getMethod(), (string) $request->getUri(), $headers, (string) $request->getBody()),
            );
        } catch (Unanswered $unanswered) {
            throw new Unreachable($request, $unanswered);
        }
        $response = $this->responses->createResponse($received->status);
        foreach ($received->headers() as [$name, $value]) {
            $response = $response->withAddedHeader($name, $value);
        }

        return $response->withBody($this->streams->createStream($received->body() ?? ''));
    }
}
