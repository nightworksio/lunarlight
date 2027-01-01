<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Matching;
use Lunarlight\Cassette\ReadError;
use Lunarlight\Cassette\Recorder;
use Lunarlight\Cassette\Refused;
use Lunarlight\Cassette\Replay;
use Lunarlight\Cassette\Scrub;
use Lunarlight\Cassette\Strayed;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Method;
use Lunarlight\Http\PathTemplate;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Redact\Keys;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Psr\Clock\ClockInterface;
use RuntimeException;
use stdClass;
use TypeError;
use ValueError;

/**
 * What a recorder and a replay do beside the vectors: a credential is sent and never handed over, a
 * recording is dated by its clock, a client says how a request went unanswered or gives it up, and
 * what is no part of a cassette is refused.
 */
final class CassetteClassesTest extends TestCase
{
    private const string TOKEN = 'not-a-real-' . 'token-made-for-this-test';

    private const string EMPTY = '{"version":1,"exchanges":[]}';

    public function testTheConstantsAreTheCrates(): void
    {
        $crate = Tables::of('cassette');
        self::assertSame($crate['LIMITS'], ['bytes' => Cassette::MOST_BYTES]);
        self::assertSame(
            $crate['FAILURES'],
            array_values(array_diff(array_column(UnansweredKind::cases(), 'value'), ['unsendable'])),
        );
    }

    public function testARecorderSendsACredentialAndHandsNoneOver(): void
    {
        $sent = [];
        $recorder = new Recorder(
            static function (Request $request) use (&$sent): Response {
                $sent[] = $request->headers()->get('authorization')?->expose();

                return self::fine();
            },
            naming: true,
            clock: Stopped::at('2026-12-14T09:00:00Z'),
        );
        $answered = $recorder->send(self::signed());
        self::assertSame(['Bearer ' . self::TOKEN], $sent);
        self::assertSame([200, 'ok'], [$answered->status, $answered->body()?->expose()]);
        $cassette = $recorder->cassette();
        self::assertSame('2026-12-14T09:00:00Z', $cassette->recordedAt);
        $written = $cassette->written();
        self::assertStringNotContainsString(self::TOKEN, $written);
        self::assertStringContainsString('[REDACTED:API_TOKEN]', $written);
        [$exchange] = $cassette->exchanges();
        self::assertSame([null, null], [$exchange->latency, $exchange->failure]);
        self::assertSame([['content-type', 'text/plain']], $exchange->response?->headers());
        $replay = new Replay(new Cassette($written), new Matching(headers: ['authorization']));
        self::assertSame('ok', $replay->send(self::signed())->body()?->expose());
        $replay->finish();
    }

    public function testATokenIsNotNamedUnlessItIsAskedFor(): void
    {
        $recorder = new Recorder(self::fine(...));
        $recorder->send(self::signed());
        $written = $recorder->cassette()->written();
        self::assertStringContainsString('[REDACTED]', $written);
        self::assertStringNotContainsString('API_TOKEN', $written);
    }

    public function testAnAnswerIsTimedByTheClockWhereItIsAskedFor(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('2026-12-14T09:00:00.250Z'));
        $slow = static function () use ($clock): Response {
            $clock->advance(1250);

            return self::fine();
        };
        $recorder = new Recorder($slow, timing: true, clock: $clock);
        $recorder->send(self::signed());
        $cassette = $recorder->cassette();
        self::assertSame(1250, $cassette->exchanges()[0]->latency);
        self::assertSame('2026-12-14T09:00:00Z', $cassette->recordedAt);
        // A recorder that sent nothing is dated by the moment it is asked.
        $idle = new Recorder($slow, clock: $clock);
        $clock->advance(500);
        self::assertSame('2026-12-14T09:00:02Z', $idle->cassette()->recordedAt);
    }

    public function testAScrubWritesWhatItIsToldInPlaceOfASecret(): void
    {
        $scrub = new Scrub(Keys::none()->named('pin'), [])
            ->knowing(new Secret(self::TOKEN))
            ->replacing(new Secret('acme-corporation'), 'acct-1')
            ->renumbering(6, 8, 100000)
            ->keeping('x-request-id')
            ->atMost(64);
        $client = static fn(): Response => new Response(
            200,
            Headers::received([['x-request-id', 'r-1'], ['x-other', 'gone']]),
            'acme-corporation ' . self::TOKEN . ' 7654321',
        );
        $recorder = new Recorder($client, $scrub);
        $recorder->send(new Request(Method::Post, 'https://api.example/')->body(str_repeat('x', 65)));
        $recorder->send(new Request(Method::Post, 'https://api.example/')->body('{"pin":"1234","password":"open"}'));
        [$long, $keyed] = $recorder->cassette()->exchanges();
        self::assertSame([null, 'too_long'], [$long->request->body->length, $long->request->body->omitted]);
        self::assertSame([['x-request-id', 'r-1']], $long->response?->headers());
        self::assertSame('acct-1 [REDACTED] 100000', $long->response->body->held());
        self::assertTrue($long->response->body->scrubbed);
        // The keys are those it was given and no others.
        self::assertSame('{"pin":"[REDACTED]","password":"open"}', $keyed->request->body->held());
    }

    public function testAHeaderNamedForACredentialIsWithheldUnlessTheScrubShowsIt(): void
    {
        $signed = new Request(Method::Post, 'https://api.example/')
            ->header('x-hub-signature', SecretText::of('sha1=0123456789abcdef0'));
        $scrubs = [
            [new Scrub(), '[REDACTED]'],
            [new Scrub()->showing('X-Hub-Signature'), 'sha1=0123456789abcdef0'],
        ];
        foreach ($scrubs as [$scrub, $kept]) {
            $recorder = new Recorder(static fn(): Response => self::fine(), $scrub);
            $recorder->send($signed);
            self::assertSame([['x-hub-signature', $kept]], $recorder->cassette()->exchanges()[0]->request->headers());
        }
    }

    public function testABodyThatIsNoTextASealedOneAndOneThatWasNotKept(): void
    {
        $answers = [new Response(200, body: "\xff\x00"), new Response(200, body: null, most: 4), self::fine()];
        $recorder = new Recorder(static function () use (&$answers): Response {
            return array_shift($answers) ?? self::fine();
        });
        $post = static fn(string $path): Request => new Request(Method::Post, "https://api.example/{$path}");
        self::assertSame("\xff\x00", $recorder->send($post('a')->body("\xfe"))->body()?->expose());
        self::assertNull($recorder->send($post('b')->body(new Secret(self::TOKEN)))->body());
        // What the request asked to read holds its answer, whatever the client read.
        $short = $recorder->send($post('c')->atMost(1));
        self::assertSame([null, 1], [$short->body(), $short->most]);
        $cassette = $recorder->cassette();
        [$bytes, $sealed, $cut] = $cassette->exchanges();
        self::assertSame(["\xfe", "\xff\x00"], [$bytes->request->body->held(), $bytes->response?->body->held()]);
        self::assertSame(['secret', 'too_long'], [
            $sealed->request->body->omitted,
            $sealed->response?->body->omitted,
        ]);
        self::assertSame('too_long', $cut->response?->body->omitted);
        $replay = new Replay($cassette);
        self::assertSame("\xff\x00", $replay->send($post('a')->body("\xfe"))->body()?->expose());
        $again = new Replay($cassette)->send($post('a')->body("\xfe")->atMost(1));
        self::assertSame([null, 1], [$again->body(), $again->most]);
    }

    public function testARequestTheClientLeavesUnansweredIsRecordedSoAndItsOwnErrorThrown(): void
    {
        $went = HttpError::of(UnansweredKind::TimedOut, 'https://api.example/v1/notes', 'it took too long', 3);
        $recorder = new Recorder(static fn(): Response => throw $went);
        self::assertSame($went, Printing::thrown(static fn(): mixed => $recorder->send(self::signed())));
        $cassette = $recorder->cassette();
        [$exchange] = $cassette->exchanges();
        self::assertNull($exchange->response);
        self::assertSame(UnansweredKind::TimedOut, $exchange->failure);
        $played = Printing::thrown(static fn(): mixed => new Replay($cassette)->send(self::signed()));
        self::assertInstanceOf(HttpError::class, $played);
        self::assertSame(
            [UnansweredKind::TimedOut, 'https://api.example/v1/notes', 'it was recorded as unanswered'],
            [$played->unanswered, $played->url, $played->reason],
        );
        self::assertSame(
            'https://api.example/v1/notes did not answer in time: it was recorded as unanswered',
            $played->getMessage(),
        );
    }

    public function testAClientsOwnErrorGivesTheSendUp(): void
    {
        $broke = new RuntimeException('the client broke');
        $recorder = new Recorder(static fn(): Response => throw $broke);
        self::assertSame($broke, Printing::thrown(static fn(): mixed => $recorder->send(self::signed())));
        self::assertSame([], $recorder->cassette()->exchanges());
    }

    public function testAClockThatThrowsGivesTheSendUp(): void
    {
        $broke = new RuntimeException('the clock broke');
        $told = 0;
        $clock = self::createStub(ClockInterface::class);
        $clock->method('now')->willReturnCallback(static function () use (&$told, $broke): DateTimeImmutable {
            return ++$told > 1 ? throw $broke : new DateTimeImmutable('2026-12-14T09:00:00Z');
        });
        $asked = 0;
        $recorder = new Recorder(static function () use (&$asked): Response {
            ++$asked;

            return self::fine();
        }, clock: $clock);
        self::assertSame($broke, Printing::thrown(static fn(): mixed => $recorder->send(self::signed())));
        self::assertSame(0, $asked);
        self::assertSame($broke, Printing::thrown(static fn(): mixed => $recorder->cassette()));
    }

    public function testARequestNoClientSendsIsNeitherSentNorRecordedNorPlayed(): void
    {
        $asked = 0;
        $recorder = new Recorder(static function () use (&$asked): Response {
            ++$asked;

            return self::fine();
        });
        $replay = new Replay(new Cassette(self::EMPTY));
        $broken = self::signed()->header('x-note', "a\nb");
        // A secret bound to another host is held to it in a body too, which the engine is not told of.
        $bound = new Secret(self::TOKEN)->onlyTo(['other.example']);
        $carried = new Request(Method::Post, 'https://api.example/')->sealedFrom(new SecretText(['key=', $bound]));
        foreach ([$recorder, $replay] as $sender) {
            foreach ([[$broken, UnansweredKind::Unsendable], [$carried, UnansweredKind::Refused]] as [$sent, $kind]) {
                $refused = Printing::thrown(static fn(): mixed => $sender->send($sent));
                self::assertInstanceOf(HttpError::class, $refused);
                self::assertSame($kind, $refused->unanswered);
                self::assertStringNotContainsString(self::TOKEN, $refused->getMessage());
            }
        }
        self::assertSame(0, $asked);
        self::assertSame([], $recorder->cassette()->exchanges());
        $replay->finish();
    }

    public function testWhatStraysIsNamedWithoutItsCredentials(): void
    {
        $recorder = new Recorder(self::fine(...));
        $recorder->send(self::signed());
        $replay = new Replay($recorder->cassette());
        $url = new SecretText(['https://api.example/v2?key=', new Secret(self::TOKEN)]);
        $refused = Printing::thrown(static fn(): mixed => $replay->send(new Request(Method::Get, $url)));
        self::assertInstanceOf(HttpError::class, $refused);
        self::assertSame(
            [UnansweredKind::Refused, 'the cassette holds no answer to it'],
            [$refused->unanswered, $refused->reason],
        );
        $strayed = Printing::thrown($replay->finish(...));
        self::assertInstanceOf(Strayed::class, $strayed);
        self::assertCount(1, $strayed->unmatched);
        self::assertStringStartsWith('GET https://api.example/v2', $strayed->unmatched[0]);
        self::assertSame([0], array_column($strayed->unused, 'place'));
        self::assertStringContainsString('/v1/notes', $strayed->unused[0]->request);
        self::assertStringNotContainsString(
            self::TOKEN,
            $refused->getMessage() . $strayed->getMessage() . $strayed->unmatched[0],
        );
        self::assertSame(['id' => 'cassette.strayed.differs', 'arguments' => ['lines' => null]], $strayed->said());
    }

    public function testAStrayPassesWhereItIsTheAnswerThatIsTested(): void
    {
        $replay = new Replay(new Cassette(self::EMPTY), straysAnswered: true);
        self::assertInstanceOf(
            HttpError::class,
            Printing::thrown(static fn(): mixed => $replay->send(self::signed())),
        );
        $replay->finish();
    }

    public function testAMatchingSaysWhatItComparesBy(): void
    {
        $all = new Matching();
        self::assertSame([[], null, []], [$all->paths, $all->query, $all->headers]);
        $some = new Matching([new PathTemplate('/notes/{id}')], ['page'], ['accept']);
        self::assertSame([['/notes/{id}'], ['page'], ['accept']], [$some->paths, $some->query, $some->headers]);
    }

    public function testACassetteASecretIsStillInIsRefusedByItsPlaces(): void
    {
        // The key is in the path in hexadecimal, which no rule that ships takes out.
        $cassette = new Cassette(
            '{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://files.example/'
                . bin2hex(self::TOKEN) . '","headers":[],"body":{"text":[]}},"failure":"broken"}]}',
        );
        $refused = Printing::thrown(
            static fn(): mixed => $cassette->scrubbed(new Scrub()->knowing(new Secret(self::TOKEN))),
        );
        self::assertInstanceOf(Refused::class, $refused);
        self::assertSame('leak', $refused->reason);
        self::assertSame(['exchange 0, in the URL'], $refused->places);
        self::assertSame(['id' => 'cassette.refused.leak', 'arguments' => ['places' => null]], $refused->said());
        self::assertStringNotContainsString(self::TOKEN, $refused->getMessage() . implode('', $refused->places));
        $recorder = new Recorder(self::fine(...), new Scrub()->knowing(new Secret(self::TOKEN)));
        $recorder->send(new Request(Method::Get, 'https://files.example/' . bin2hex(self::TOKEN)));
        $held = Printing::thrown(static fn(): mixed => $recorder->cassette());
        self::assertInstanceOf(Refused::class, $held);
        self::assertSame('leak', $held->reason);
        // What ships scrubs one whose secrets nobody told it of.
        self::assertCount(1, $cassette->scrubbed()->exchanges());
    }

    public function testACassetteLongerThanIsReadIsNotWritten(): void
    {
        $body = str_repeat('x', Cassette::MOST_BYTES);
        $text = '{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://api.example/","headers":[],'
            . '"body":{"text":["' . $body . '"]}},"failure":"broken"}]}';
        $cassette = new Cassette($text, 2 * Cassette::MOST_BYTES);
        self::assertSame(Cassette::MOST_BYTES, $cassette->exchanges()[0]->request->body->length);
        $refused = Printing::thrown($cassette->written(...));
        self::assertInstanceOf(ReadError::class, $refused);
        self::assertSame('too_long', $refused->reason);
        $said = $refused->said();
        self::assertSame('cassette.read.too_long', $said['id'] ?? null);
        self::assertIsInt($said['arguments']['limit'] ?? null);
    }

    /** @return array<string, array{class-string, string, Closure(): mixed}> */
    public static function refused(): array
    {
        $empty = static fn(): Cassette => new Cassette(self::EMPTY);

        return [
            'fewer bytes than none' => [
                ValueError::class,
                'the bytes of a cassette is a count from 0, not -1',
                static fn(): mixed => new Cassette('', -1),
            ],
            'a shape that is none' => [
                TypeError::class,
                'a Shape was expected',
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Scrub(shapes: ['acme_[a-z]{8}']),
            ],
            'ids of less than no digits' => [
                ValueError::class,
                'the digits of an id is a count from 0, not -1',
                static fn(): mixed => new Scrub()->renumbering(-1, 8, 1),
            ],
            'ids of at most less than none' => [
                ValueError::class,
                'the digits of an id is a count from 0, not -2',
                static fn(): mixed => new Scrub()->renumbering(1, -2, 1),
            ],
            'a first id below 0' => [
                ValueError::class,
                'the first id is a count from 0, not -3',
                static fn(): mixed => new Scrub()->renumbering(1, 8, -3),
            ],
            'a body of less than nothing' => [
                ValueError::class,
                'the bytes of a body is a count from 0, not -1',
                static fn(): mixed => new Scrub()->atMost(-1),
            ],
            'a secret that is no text' => [
                ValueError::class,
                'a secret held in a text is not UTF-8',
                static fn(): mixed => $empty()->scrubbed(new Scrub()->knowing(new Secret("\xFF"))),
            ],
            'a secret of a recorder that is no text' => [
                ValueError::class,
                'a secret held in a text is not UTF-8',
                static fn(): mixed => new Recorder(self::fine(...), new Scrub()->knowing(new Secret("\xFF"))),
            ],
            'a path that is no template' => [
                TypeError::class,
                'a PathTemplate was expected',
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Matching(['/notes/{id}']),
            ],
            'a client that is no callable' => [
                TypeError::class,
                'a client is a callable',
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Recorder(new stdClass()),
            ],
            'a clock that is none' => [
                TypeError::class,
                'a Lunarlight\\Clock\\Clock or a Psr\\Clock\\ClockInterface was expected',
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Recorder(self::fine(...), clock: new stdClass()),
            ],
            'an answer that is no response' => [
                TypeError::class,
                'a client answers an Http\\Response',
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Recorder(static fn(): string => 'ok')->send(self::signed()),
            ],
        ];
    }

    /**
     * @param class-string $class
     * @param Closure(): mixed $call
     */
    #[DataProvider('refused')]
    public function testWhatIsNoPartOfACassetteIsRefused(string $class, string $said, Closure $call): void
    {
        $refused = Printing::thrown($call);
        self::assertSame($class, $refused::class);
        self::assertSame($said, $refused->getMessage());
    }

    /** A request that carries a token of a name. */
    private static function signed(): Request
    {
        return new Request(Method::Get, 'https://api.example/v1/notes')
            ->header('authorization', new SecretText(['Bearer ', new Secret(self::TOKEN, 'API_TOKEN')]));
    }

    /** What a client that answers all of it answers. */
    private static function fine(): Response
    {
        return new Response(200, Headers::received([['content-type', 'text/plain']]), 'ok');
    }
}
