<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Egress;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\Secret;
use Lunarlight\Socket;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\WebSocketServer;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * Nothing a class of `Lunarlight\Egress\` holds can be printed past what it is (AGENTS.md rule 3),
 * as each other component's test holds its own: each made, printed every way PHP prints an object
 * and refused by `serialize`. A proxy's URL may carry a password, a key is a secret, a socket's URL
 * may carry a ticket and a message what another service put in it. A refusal names its fault and
 * nothing of what it read. The credential here is made up.
 */
final class EgressPrintsNothingTest extends TestCase
{
    /** A password, and a ticket a service hands out to connect with. */
    private const string HELD = 'pw_n0t-a-real-one-3e';

    /**
     * Every class of egress the extension registers objects of, and what its socket receives, as
     * each other component's `made()` lists its own.
     *
     * @return array<string, non-empty-list<(Closure(): object)|string|null>>
     */
    public static function made(): array
    {
        return [
            Egress\Policy::class => [static fn(): object => self::policy(), self::HELD],
            Egress\ProxyAt::class => [
                static fn(): object => new Egress\Policy()->proxyAt(self::proxy()),
                self::HELD,
                base64_encode('user:' . self::HELD),
            ],
            Egress\NotAHost::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Egress\Policy()->only(['https://u:' . self::HELD . '@example.com/']),
                ),
                self::HELD,
            ],
            Egress\NotAPinList::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => new Egress\Policy()->pins(self::HELD)),
                self::HELD,
            ],
            Egress\NotAProxy::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Egress\Policy()->proxyAt('ftp://user:' . self::HELD . '@proxy.example/'),
                ),
                self::HELD,
            ],
            Egress\Inward::class => [
                static fn(): object => Printing::thrown(self::misdirected(...)),
                self::HELD,
            ],
            Egress\BuildError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Egress\WebSocket::open(
                        new Socket\Handshake('wss://example.com/'),
                        new Egress\Policy()->proxy('http://user:' . self::HELD . '@proxy.example/'),
                    ),
                ),
                self::HELD,
            ],
            Egress\WebSocket::class => [static fn(): object => self::socket()[0], self::HELD],
            Socket\Received::class => [static fn(): object => self::received(), self::HELD],
        ];
    }

    /** A dial judged that writes a secret bound to another host. */
    private static function misdirected(): Socket\Dial
    {
        $secret = new Secret(self::HELD, 'SMTP_PASSWORD')->boundTo(Bound::of(['mail.example.com']));

        return new Egress\Policy()->dialing(Socket\Dial::tls('mail.example.org', 465)->writing($secret));
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** A proxy's URL with a user and the password. */
    private static function proxy(): Secret
    {
        return new Secret('https://user:' . self::HELD . '@proxy.example:8443/');
    }

    /** A policy that holds the proxy, and an identity whose key is the password. */
    private static function policy(): Egress\Policy
    {
        return new Egress\Policy()->proxy(self::proxy())->identity('', new Secret(self::HELD));
    }

    /**
     * A socket to a server of this suite, whose URL carries the password as its ticket, and the
     * server, which stops when it is let go.
     *
     * @return array{Egress\WebSocket, WebSocketServer}
     */
    private static function socket(): array
    {
        $server = WebSocketServer::started('echo');
        $handshake = new Socket\Handshake(new Secret($server->url('/live?ticket=') . self::HELD))
            ->cleartextAllowed();
        $policy = new Egress\Policy()->outward(Egress\Outward::InternalAllowed);

        return [Egress\WebSocket::open($handshake, $policy), $server];
    }

    /** A message that carries the password, as the socket received it back. */
    private static function received(): Socket\Received
    {
        [$socket, $server] = self::socket();
        $socket->send(self::HELD);
        $received = $socket->receive(5_000);
        unset($server);

        return $received ?? throw new RuntimeException('a message arrives');
    }
}
