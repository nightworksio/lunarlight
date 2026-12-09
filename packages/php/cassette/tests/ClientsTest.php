<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Lunarlight\Cassette\Answered;
use Lunarlight\Cassette\Asked;
use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Exchange;
use Lunarlight\Cassette\Omission;
use Lunarlight\Cassette\Psr18;
use Lunarlight\Cassette\Received;
use Lunarlight\Cassette\Replay;
use Lunarlight\Cassette\Sent;
use Lunarlight\Cassette\Symfony;
use Lunarlight\Http\Unanswered;
use Nyholm\Psr7\Factory\Psr17Factory;
use Nyholm\Psr7\Request;
use PHPUnit\Framework\TestCase;
use Symfony\Contracts\HttpClient\Exception\ClientExceptionInterface;

/**
 * Code written against PSR-18 or Symfony's client is answered from a cassette as it would
 * be by the server. `VectorsTest` holds both clients to every replay the vectors describe.
 */
final class ClientsTest extends TestCase
{
    private const string URL = 'https://api.example/orders?page=2';

    public function testAPsr18ClientIsAnsweredWithTheStatusHeadersAndBodyThatWereRecorded(): void
    {
        $replay = new Replay(self::cassette());
        $factory = new Psr17Factory();
        $client = new Psr18\Client($replay, $factory, $factory);

        $response = $client->sendRequest(
            new Request('POST', self::URL, ['Content-Type' => 'application/json'], '{"id":1}'),
        );
        self::assertSame(201, $response->getStatusCode());
        self::assertSame(['a=1', 'b=2'], $response->getHeader('Set-Cookie'));
        self::assertSame('text/plain', $response->getHeaderLine('content-type'));
        self::assertSame('made', (string) $response->getBody());

        $failed = new Request('GET', 'https://api.example/slow');
        try {
            $client->sendRequest($failed);
            self::fail('it was answered');
        } catch (Psr18\Unreachable $unreachable) {
            self::assertSame(Unanswered::TimedOut, $unreachable->kind);
            self::assertSame($failed, $unreachable->getRequest());
            self::assertSame('it was recorded as unanswered', $unreachable->getMessage());
            self::assertNull($unreachable->getPrevious());
        }
        $missing = $client->sendRequest(new Request('GET', 'https://api.example/missing'));
        self::assertSame(404, $missing->getStatusCode());
        self::assertSame('', (string) $missing->getBody(), 'a body that was not kept is an empty one');
        $replay->finish();

        try {
            $client->sendRequest(new Request('GET', 'https://api.example/other?token=hunter2'));
            self::fail('it was answered');
        } catch (Psr18\Unreachable $unreachable) {
            self::assertSame(Unanswered::Refused, $unreachable->kind);
            self::assertSame('the cassette holds no answer to it', $unreachable->getMessage());
        }
    }

    public function testASymfonyClientIsAnsweredWithTheStatusHeadersAndBodyThatWereRecorded(): void
    {
        $replay = new Replay(self::cassette());
        $client = new Symfony\Client($replay);

        $response = $client->request('POST', 'https://api.example/orders', [
            'query' => ['page' => 2],
            'headers' => ['Content-Type' => 'application/json'],
            'body' => '{"id":1}',
        ]);
        self::assertSame(201, $response->getStatusCode());
        self::assertSame(['a=1', 'b=2'], $response->getHeaders()['set-cookie']);
        self::assertSame(['text/plain'], $response->getHeaders()['content-type']);
        self::assertSame('made', $response->getContent());

        try {
            $client->request('GET', 'https://api.example/slow');
            self::fail('it was answered');
        } catch (Symfony\Unreachable $unreachable) {
            self::assertSame(Unanswered::TimedOut, $unreachable->kind);
            self::assertSame('it was recorded as unanswered', $unreachable->getMessage());
            self::assertNull($unreachable->getPrevious());
        }
        $missing = $client->request('GET', 'https://api.example/missing');
        self::assertSame(404, $missing->getStatusCode());
        self::assertSame('', $missing->getContent(false), 'a body that was not kept is an empty one');
        $replay->finish();
        $this->expectException(ClientExceptionInterface::class);
        $missing->getContent();
    }

    public function testASymfonyClientSendsABodyThatComesInPiecesWhole(): void
    {
        $pieces = static function (): iterable {
            yield '{"id"';
            yield ':1}';
        };
        $replay = new Replay(self::cassette())->repeating();
        $client = new Symfony\Client($replay);
        $headers = ['Content-Type' => 'application/json'];
        self::assertSame(
            'made',
            $client->request('POST', self::URL, ['headers' => $headers, 'body' => $pieces()])->getContent(),
        );

        $file = fopen('php://memory', 'w+');
        self::assertIsResource($file);
        fwrite($file, '{"id":1}');
        rewind($file);
        self::assertSame(
            'made',
            $client->request('POST', self::URL, ['headers' => $headers, 'body' => $file])->getContent(),
        );

        $this->expectException(Symfony\Unreachable::class);
        $client->request('POST', self::URL, ['headers' => $headers, 'body' => '{"id":2}']);
    }

    public function testASymfonyClientKeepsTheOptionsItIsGivenAndStreamsItsAnswers(): void
    {
        $replay = new Replay(self::cassette())->repeating();
        $client = new Symfony\Client($replay);
        $scoped = $client->withOptions(
            ['base_uri' => 'https://api.example/', 'headers' => ['Content-Type' => 'application/json']],
        );
        self::assertNotSame($client, $scoped);

        $response = $scoped->request('POST', 'orders?page=2', ['body' => '{"id":1}']);
        $streamed = '';
        foreach ($scoped->stream($response) as $chunk) {
            $streamed .= $chunk->getContent();
        }
        self::assertSame('made', $streamed);

    }

    public function testEitherClientSendsEachHeaderAsItIsWritten(): void
    {
        $sent = [];
        $server = new Server(static function (Sent $request) use (&$sent): Received {
            $sent[] = $request->headers();

            return new Received(204, [], '');
        });
        $factory = new Psr17Factory();
        new Psr18\Client($server, $factory, $factory)->sendRequest(
            new Request('GET', self::URL, ['1' => 'a', 'X-At' => '12:30']),
        );
        new Symfony\Client($server)->request('GET', self::URL, ['headers' => ['X-At' => '12:30']])->getStatusCode();
        self::assertSame([['1', 'a'], ['X-At', '12:30']], \array_slice($sent[0], -2));
        self::assertContains(['X-At', '12:30'], $sent[1]);
    }

    private static function cassette(): Cassette
    {
        return new Cassette([
            new Exchange(
                new Asked('POST', self::URL, Make::headers('Content-Type: application/json'), Body::of('{"id":1}')),
                Make::answered(
                    201,
                    'made',
                    Make::headers('Set-Cookie: a=1', 'Set-Cookie: b=2', 'Content-Type: text/plain'),
                ),
            ),
            new Exchange(Make::asked('https://api.example/slow'), Unanswered::TimedOut),
            new Exchange(
                Make::asked('https://api.example/missing'),
                new Answered(404, [], Body::omitted(Omission::TooLong)),
            ),
        ]);
    }
}
