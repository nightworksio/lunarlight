<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Cassette;
use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * Nothing a class of `Lunarlight\Cassette\` holds can be printed past what it is (AGENTS.md rule
 * 3), as NothingPrintsTest holds every other class the extension registers: each made, printed every
 * way PHP prints an object and refused by `serialize`. A cassette written elsewhere may hold a
 * credential in a URL, a header and a body, and a dump of what is read of it shows none of the
 * three. The credential here is made up.
 */
final class CassettePrintsNothingTest extends TestCase
{
    /** A ticket a service put where a value goes. */
    private const string TICKET = 'tkt_n0t-a-real-one-7c';

    /**
     * Every class of cassette the extension registers objects of, as
     * {@see NothingPrintsTest::made()} lists those of the other components.
     *
     * @return array<string, non-empty-list<(Closure(): object)|string|null>>
     */
    public static function made(): array
    {
        return [
            Cassette\ReadError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Cassette\Cassette('{"' . self::TICKET . '":1}'),
                ),
                self::TICKET,
            ],
            Cassette\Refused::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Cassette\Cassette(
                        '{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://api.example/'
                            . bin2hex(self::TICKET) . '","headers":[],"body":{"text":[]}},"failure":"broken"}]}',
                    )->scrubbed(self::scrub()),
                ),
                self::TICKET,
                bin2hex(self::TICKET),
            ],
            Cassette\Strayed::class => [static fn(): object => self::strayed(), self::TICKET],
            Cassette\Unused::class => [static fn(): object => self::strayed()->unused[0], self::TICKET],
            Cassette\Cassette::class => [static fn(): object => self::cassette(), self::TICKET],
            Cassette\Exchange::class => [static fn(): object => self::exchange(), self::TICKET],
            Cassette\Asked::class => [static fn(): object => self::exchange()->request, self::TICKET],
            Cassette\Answered::class => [
                static fn(): object => self::exchange()->response ?? throw new RuntimeException('it was answered'),
                self::TICKET,
            ],
            Cassette\Body::class => [static fn(): object => self::exchange()->request->body, self::TICKET],
            Cassette\Scrub::class => [
                static fn(): object => self::scrub()->replacing(new Secret(self::TICKET), 'ticket')->keeping('etag'),
                self::TICKET,
            ],
            Cassette\Matching::class => [
                static fn(): object => new Cassette\Matching(headers: ['authorization']),
                self::TICKET,
            ],
            Cassette\Replay::class => [
                static fn(): object => new Cassette\Replay(self::cassette()),
                self::TICKET,
            ],
            Cassette\Recorder::class => [
                static function (): object {
                    $recorder = new Cassette\Recorder(
                        static fn(): Response => new Response(200, body: self::TICKET),
                        self::scrub(),
                    );
                    $recorder->send(new Request(Method::Post, 'https://api.example/')->body(self::TICKET));

                    return $recorder;
                },
                self::TICKET,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    public function testAScrubSaysHowMuchItIsToldAndNoneOfIt(): void
    {
        self::assertSame(
            ['knowing' => 1, 'replacing' => 0, 'keeping' => ['etag'], 'at_most' => 9],
            self::scrub()->keeping('etag')->atMost(9)->__debugInfo(),
        );
        self::assertNull(new Cassette\Scrub()->__debugInfo()['at_most']);
    }

    /** A cassette that holds the ticket in a URL's query, a header and both bodies. */
    private static function cassette(): Cassette\Cassette
    {
        $said = '"headers":["x-key: ' . self::TICKET . '"],"body":{"text":["' . self::TICKET . '"]}}';

        return new Cassette\Cassette(
            '{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://api.example/?token=' . self::TICKET
                . '",' . $said . ',"response":{"status":200,' . $said . '}]}',
        );
    }

    /** The exchange of a cassette that holds the ticket. */
    private static function exchange(): Cassette\Exchange
    {
        return self::cassette()->exchanges()[0];
    }

    /** A scrub told of the ticket. */
    private static function scrub(): Cassette\Scrub
    {
        return new Cassette\Scrub()->knowing(new Secret(self::TICKET));
    }

    /** What a replay nothing was asked of strayed by. */
    private static function strayed(): Cassette\Strayed
    {
        $strayed = Printing::thrown(new Cassette\Replay(self::cassette())->finish(...));

        return $strayed instanceof Cassette\Strayed ? $strayed : throw $strayed;
    }
}
