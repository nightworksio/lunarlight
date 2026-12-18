<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Secret\Secret;
use Lunarlight\Socket;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * Nothing a class of `Lunarlight\Socket\` holds can be printed past what it is (AGENTS.md rule 3),
 * as NothingPrintsTest holds every other class the extension registers: each made, printed every
 * way PHP prints an object and refused by `serialize`. A handshake's URL may carry a ticket and its
 * headers a token, and a message what another service put in it: a dump shows the URL withheld,
 * the headers by their names and a message by its length. A refusal names its fault and nothing of
 * what it read. The credential here is made up.
 */
final class SocketPrintsNothingTest extends TestCase
{
    /** A ticket a service hands out to connect with. */
    private const string TICKET = 'tkt_n0t-a-real-one-7c';

    /**
     * Every class of socket the extension registers objects of, as {@see NothingPrintsTest::made()}
     * lists those of the other components.
     *
     * @return array<string, non-empty-list<(Closure(): object)|string|null>>
     */
    public static function made(): array
    {
        return [
            Socket\FrameError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Socket\Frames()->feed("\x81\x02\xff" . self::TICKET),
                ),
                self::TICKET,
            ],
            Socket\NotASocket::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Socket\Handshake('wss://u:' . self::TICKET . '@example.com/')->place(),
                ),
                self::TICKET,
            ],
            Socket\NotADial::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Socket\Dial::tls(self::TICKET . '_', 25)),
                self::TICKET,
            ],
            Socket\Arrived::class => [static fn(): object => self::arrived(), self::TICKET],
            Socket\Frames::class => [
                static function (): object {
                    $frames = new Socket\Frames();
                    $frames->feed("\x01\x15" . self::TICKET);

                    return $frames;
                },
                self::TICKET,
            ],
            // A frame and a close are written by static methods alone.
            Socket\Frame::class => [null, self::TICKET],
            Socket\Close::class => [null, self::TICKET],
            Socket\Place::class => [static fn(): object => self::handshake()->place(), self::TICKET],
            Socket\Handshake::class => [static fn(): object => self::handshake(), self::TICKET],
            // A dial holds a host and a port, which are no credential.
            Socket\Dial::class => [static fn(): object => Socket\Dial::tls('example.com', 465), self::TICKET],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** A handshake whose URL carries the ticket in its query, and whose headers carry it too. */
    private static function handshake(): Socket\Handshake
    {
        return new Socket\Handshake(new Secret('wss://example.com/live?ticket=' . self::TICKET))
            ->header('X-Ticket', self::TICKET)
            ->header('Authorization', new Secret('Bearer ' . self::TICKET))
            ->protocol('v1');
    }

    /** A text message that carries the ticket. */
    private static function arrived(): Socket\Arrived
    {
        $arrived = new Socket\Frames()->feed("\x81\x15" . self::TICKET);

        return $arrived[0] ?? throw new RuntimeException('a message arrives');
    }
}
