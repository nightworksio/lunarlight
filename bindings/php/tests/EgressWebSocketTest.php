<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Error;
use Lunarlight\Egress\BuildError;
use Lunarlight\Egress\BuildKind;
use Lunarlight\Egress\Outward;
use Lunarlight\Egress\Policy;
use Lunarlight\Egress\WebSocket;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Socket\Handshake;
use Lunarlight\Socket\Received;
use Lunarlight\Socket\ReceivedKind;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\WebSocketServer;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use TypeError;
use ValueError;

/**
 * `Lunarlight\Egress\WebSocket` against a server on loopback that this suite starts: what it
 * sends and receives, a ping each way, a close from either side, a wait that ends with nothing,
 * a send that takes longer than the policy's idle, and what the policy refuses before anything
 * is dialled. Loopback is internal, so each socket here opens under a policy that allows internal
 * addresses, and one under the standard policy is refused.
 */
final class EgressWebSocketTest extends TestCase
{
    /** A ticket a service hands out to connect with, which no dump shows. */
    private const string TICKET = 'tkt_n0t-a-real-one-9d';

    public function testTextAndBinaryMessagesGoBothWays(): void
    {
        $server = WebSocketServer::started('echo');
        $handshake = new Handshake($server->url())->cleartextAllowed();
        $socket = WebSocket::open($handshake, new Policy()->outward(Outward::InternalAllowed));

        $socket->send('hello');
        $socket->send(new Secret(self::TICKET));
        $socket->sendBinary("\x00\xff");

        self::assertSame([ReceivedKind::Text, 'hello', 5, null], self::shown(self::next($socket)));
        self::assertSame([ReceivedKind::Text, self::TICKET, 21, null], self::shown(self::next($socket)));
        self::assertSame([ReceivedKind::Binary, "\x00\xff", 2, null], self::shown(self::next($socket)));
        $socket->close();
    }

    /** The examples of `.docs/guides/websockets-in-php.md`, which quotes these lines. */
    public function testTheGuidesExamplesRun(): void
    {
        $server = WebSocketServer::started('echo');
        $messages = [];

        $handshake = new Handshake($server->url('/live'));
        $policy = new Policy()->outward(Outward::InternalAllowed)->idle(30_000);
        $socket = WebSocket::open($handshake, $policy);

        $socket->send('{"op":"subscribe"}');
        while (($received = $socket->receive(1_000)) !== null) {
            if ($received->kind === ReceivedKind::Closed) {
                break;
            }
            $messages[] = $received->data();
        }
        $socket->close();

        self::assertSame(['{"op":"subscribe"}'], $messages);
    }

    public function testASecretIsWrittenOverAPlainSocketOnlyWhereCleartextIsAllowed(): void
    {
        $server = WebSocketServer::started('echo');
        $socket = self::opened($server);
        $refused = Printing::thrown(static fn() => $socket->send(new Secret(self::TICKET)));

        self::assertInstanceOf(HttpError::class, $refused);
        self::assertStringEndsWith(
            'may not be reached: the connection is not secured yet, so no secret is written over it',
            $refused->getMessage(),
        );
        self::assertStringNotContainsString(self::TICKET, $refused->getMessage());
    }

    public function testAMessageLongerThanAFrameOfSixteenBitsArrivesWhole(): void
    {
        $server = WebSocketServer::started('echo');
        $socket = self::opened($server);

        $socket->send('huge');

        self::assertSame(
            [ReceivedKind::Binary, str_repeat('h', 70_000), 70_000, null],
            self::shown(self::next($socket)),
        );
    }

    public function testAPingIsAnsweredAndAPongIsHeard(): void
    {
        $server = WebSocketServer::started('echo');
        $socket = self::opened($server);

        self::assertTrue($socket->ping());
        self::assertSame([ReceivedKind::Heard, '', 0, null], self::shown(self::next($socket)));

        // The server's ping is answered by the socket as it is received, and the server says so.
        $socket->send('ping-me');
        self::assertSame(ReceivedKind::Heard, self::next($socket)->kind);
        self::assertSame('ponged p', self::next($socket)->data());
    }

    public function testAServersCloseIsReceivedWithItsCode(): void
    {
        $server = WebSocketServer::started('echo');
        $socket = self::opened($server);

        $socket->send('close-me');

        self::assertSame([ReceivedKind::Closed, '', 0, 4000], self::shown(self::next($socket)));
    }

    public function testAClosedSocketSendsNothing(): void
    {
        $server = WebSocketServer::started('echo');
        $socket = self::opened($server);
        $socket->close(4001);

        $refused = Printing::thrown(static fn() => $socket->send('after'));

        self::assertInstanceOf(HttpError::class, $refused);
        $socket->close(70_000);
    }

    public function testAWaitWithNothingArrivingIsNullAndLosesNothing(): void
    {
        $server = WebSocketServer::started('echo');
        $socket = self::opened($server, new Policy()->idle(100));

        self::assertNull($socket->receive(0));
        self::assertNull($socket->receive(50));
        self::assertNull($socket->receive());
        $socket->send('still here');
        self::assertSame('still here', self::next($socket)->data());
    }

    /** A receive waits past its first slice for what arrives later. */
    public function testAReceiveWaitsForWhatArrivesAfterASlice(): void
    {
        $server = WebSocketServer::started('echo');
        $socket = self::opened($server);
        $socket->send('later');

        self::assertSame('later', self::next($socket)->data());
    }

    /** A receive waits in slices, so a signal's handler runs within one and the receive answers null. */
    public function testASignalCutsAReceiveShort(): void
    {
        if (!function_exists('pcntl_alarm')) {
            self::markTestSkipped('pcntl is not loaded');
        }
        $server = WebSocketServer::started('silent');
        $socket = self::opened($server);
        $handled = false;
        pcntl_async_signals(true);
        pcntl_signal(SIGALRM, static function () use (&$handled): void {
            $handled = true;
        });
        $started = hrtime(true);
        pcntl_alarm(1);
        try {
            $received = $socket->receive(30_000);
        } finally {
            pcntl_alarm(0);
            pcntl_signal(SIGALRM, SIG_DFL);
        }
        $waited = (hrtime(true) - $started) / 1e9;

        self::assertNull($received);
        self::assertTrue($handled);
        self::assertLessThan(5.0, $waited);
    }

    public function testASendLongerThanTheIdleTimesOut(): void
    {
        $server = WebSocketServer::started('silent');
        $socket = self::opened($server, new Policy()->idle(200));
        $refused = Printing::thrown(static function () use ($socket): void {
            for ($sent = 0; $sent < 64; $sent++) {
                $socket->sendBinary(str_repeat("\x00", 4 << 20));
            }
        });

        self::assertInstanceOf(HttpError::class, $refused);
        self::assertSame(UnansweredKind::TimedOut, $refused->unanswered);
        self::assertStringContainsString('nothing came back in the time the policy gives', $refused->getMessage());
    }

    public function testThePolicyRefusesAPrivateAddressBeforeAnythingIsDialled(): void
    {
        foreach (['ws://127.0.0.1:1/', 'ws://10.0.0.1/', 'ws://[::1]/', 'wss://localhost/'] as $url) {
            $refused = Printing::thrown(static fn() => WebSocket::open(new Handshake($url)));

            self::assertInstanceOf(HttpError::class, $refused, $url);
            self::assertSame(UnansweredKind::Refused, $refused->unanswered, $url);
        }
    }

    public function testAUrlNoSocketOpensToIsRefused(): void
    {
        $refused = Printing::thrown(static fn() => WebSocket::open(new Handshake('https://example.com/')));

        self::assertInstanceOf(HttpError::class, $refused);
        self::assertSame(UnansweredKind::Refused, $refused->unanswered);
    }

    public function testAPortNothingListensOnIsNoConnection(): void
    {
        $server = WebSocketServer::started('echo');
        $port = $server->port;
        unset($server);
        $refused = Printing::thrown(static fn() => self::opened(null, null, "ws://127.0.0.1:{$port}/"));

        self::assertInstanceOf(HttpError::class, $refused);
        self::assertSame(UnansweredKind::Unconnected, $refused->unanswered);
    }

    public function testAnOpeningNobodyAnswersEndsWithinTheConnectTime(): void
    {
        // Accepted by the system, and never answered.
        $silent = stream_socket_server('tcp://127.0.0.1:0');
        self::assertIsResource($silent);
        $port = parse_url('tcp://' . stream_socket_get_name($silent, false), PHP_URL_PORT);
        $began = hrtime(true);
        $url = "ws://127.0.0.1:{$port}/";
        $refused = Printing::thrown(static fn() => self::opened(null, new Policy()->connect(300), $url));
        $took = (hrtime(true) - $began) / 1e6;
        fclose($silent);

        self::assertInstanceOf(HttpError::class, $refused);
        self::assertSame(UnansweredKind::TimedOut, $refused->unanswered);
        self::assertStringContainsString('it did not open in time', $refused->getMessage());
        self::assertLessThan(1_500, $took, 'it waited no longer than its connect time');
    }

    public function testAPolicyNoSocketOpensUnderIsABuildError(): void
    {
        $refused = Printing::thrown(
            static fn() => WebSocket::open(
                new Handshake('wss://example.com/'),
                new Policy()->outward(Outward::NamesUnchecked),
            ),
        );

        self::assertInstanceOf(BuildError::class, $refused);
        self::assertSame([BuildKind::Unchecked, BuildKind::Unchecked, 'unchecked'], [
            $refused->reason,
            $refused->reason(),
            $refused->kind(),
        ]);
        $code = Code::declare('ACME_E0001', 500, 'Unbuilt', 'Check.', 'https://acme.example/errors');
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
    }

    public function testWhatIsSentIsOfAType(): void
    {
        $server = WebSocketServer::started('echo');
        $socket = self::opened($server);

        $this->expectException(TypeError::class);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $socket->send(...[7]);
    }

    public function testAWaitBelowZeroIsAValueError(): void
    {
        $server = WebSocketServer::started('echo');
        $socket = self::opened($server);

        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a wait in milliseconds is a count from 0, not -1');
        $socket->receive(-1);
    }

    public function testNoPrintingShowsTheTicketOrAMessage(): void
    {
        $server = WebSocketServer::started('echo');
        $handshake = new Handshake(new Secret($server->url('/live?ticket=') . self::TICKET))->cleartextAllowed();
        $socket = WebSocket::open($handshake, new Policy()->outward(Outward::InternalAllowed));

        Printing::showsNothing(WebSocket::class, static fn(): object => $socket, self::TICKET);
        self::assertSame(['url' => '[REDACTED]', 'idle' => 30_000], $socket->__debugInfo());
        $socket->send(self::TICKET);
        $received = self::next($socket);
        Printing::showsNothing(Received::class, static fn(): object => $received, self::TICKET);
        self::assertSame(['kind' => 'text', 'length' => 21, 'code' => null], $received->__debugInfo());
    }

    public function testOnlyTheExtensionMakesASocketOrWhatItReceived(): void
    {
        foreach ([WebSocket::class, Received::class, BuildError::class] as $class) {
            $scope = self::class;
            $made = Printing::thrown(static fn(string $class): object => new $class(), $class);
            self::assertInstanceOf(Error::class, $made);
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", $made->getMessage());
        }
    }

    /** A socket to `server`, or to `url`, under `policy` with internal addresses allowed; neither holds a secret. */
    private static function opened(?WebSocketServer $server, ?Policy $policy = null, ?string $url = null): WebSocket
    {
        $policy = ($policy ?? new Policy())->outward(Outward::InternalAllowed);
        $url ??= $server?->url() ?? throw new RuntimeException('a server or a URL');

        return WebSocket::open(new Handshake($url), $policy);
    }

    /** What arrived next, within a few seconds. */
    private static function next(WebSocket $socket): Received
    {
        return $socket->receive(5_000) ?? throw new RuntimeException('nothing arrived');
    }

    /**
     * What `received` is, by its kind, what it carried, its length and a close's code.
     *
     * @return array{ReceivedKind, string, int, ?int}
     */
    private static function shown(Received $received): array
    {
        return [$received->kind, $received->data(), $received->length, $received->code];
    }

}
