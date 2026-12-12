<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use ArrayObject;
use Closure;
use DateTimeImmutable;
use Error;
use Lunarlight\Cassette\Answered;
use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Exchange;
use Lunarlight\Cassette\Matching;
use Lunarlight\Cassette\Omission;
use Lunarlight\Cassette\ReadError;
use Lunarlight\Cassette\Recorder;
use Lunarlight\Cassette\Refused;
use Lunarlight\Cassette\Replay;
use Lunarlight\Cassette\Scrub;
use Lunarlight\Cassette\Sent;
use Lunarlight\Cassette\Strayed;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Response;
use Lunarlight\Http\Unanswered;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Files;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use Throwable;

/** Recording a conversation, replaying it, and telling a request from another. */
final class PlayTest extends TestCase
{
    private const string NOTES = 'https://api.example/notes';

    private const string KEY = 'hunter2-hunter2';

    /** What the Rust crate records of the same conversation. */
    private const string FILE = 'crates/lunarlight-cassette/tests/recording/notes.cassette';

    private static function answer(string $body): Response
    {
        return new Response(200, [['Content-Type', 'a/b']], $body);
    }

    /** A GET of `url` that carries the key, as the code under test sends it. */
    private static function asking(string $url = self::NOTES): Sent
    {
        return new Sent('GET', $url, [['Authorization', 'Bearer ' . self::KEY]]);
    }

    /** What `send` fails with. */
    private static function failure(Closure $send): Throwable
    {
        try {
            $send();
        } catch (Throwable $error) {
            return $error;
        }
        self::fail('it answered');
    }

    private static function unanswered(Replay $replay, Sent $request): HttpError
    {
        $error = self::failure(static fn(): Response => $replay->send($request));
        self::assertInstanceOf(HttpError::class, $error);

        return $error;
    }

    /** A clock that stands still until it is moved. */
    private static function stopped(): StoppedClock
    {
        return new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00.75Z'));
    }

    private static function refusal(Recorder $recorder): Refused
    {
        $error = self::failure(static fn(): Cassette => $recorder->cassette());
        self::assertInstanceOf(Refused::class, $error);

        return $error;
    }

    private static function strayed(Replay $replay): Strayed
    {
        $error = self::failure($replay->finish(...));
        self::assertInstanceOf(Strayed::class, $error);

        return $error;
    }

    public function testWhatWasRecordedIsReplayedWithoutTheSecret(): void
    {
        $timedOut = new HttpError(Unanswered::TimedOut, self::NOTES, 'slow');
        $server = Server::scripted(self::answer('["' . self::KEY . '"]'), $timedOut);
        $recorder = new Recorder($server, self::stopped())->knows(Secret::of(self::KEY));
        self::assertSame('["' . self::KEY . '"]', $recorder->send(self::asking())->body());
        self::assertSame($timedOut, self::failure(static fn(): Response => $recorder->send(self::asking())));
        $made = $recorder->cassette();
        $file = $made->toJson();
        self::assertSame(Files::read(Files::repository(self::FILE)), $file);
        self::assertSame(Make::exposed(Cassette::fromJson($file)), Make::exposed($made));
        $replay = new Replay($made);
        $played = $replay->send(new Sent('GET', self::NOTES, [['Authorization', 'Bearer test']]));
        self::assertSame([200, [['Content-Type', 'a/b']], '["[REDACTED]"]'], [
            $played->status,
            $played->headers(),
            $played->body(),
        ]);
        $failed = self::unanswered($replay, new Sent('GET', self::NOTES));
        self::assertSame(
            [Unanswered::TimedOut, 'it was recorded as unanswered'],
            [$failed->unanswered, $failed->reason],
        );
        $replay->finish();
    }

    public function testANameAndATimeAreWrittenWhereThatWasAskedFor(): void
    {
        $clock = self::stopped();
        $slow = new Server(static function () use ($clock): Response {
            $clock->advance(48);

            return self::answer('');
        });
        $recorder = new Recorder($slow, $clock)
            ->naming()
            ->timing()
            ->knows(Secret::named('API_TOKEN', self::KEY), Secret::of('other'), Secret::of(''));
        $recorder->send(self::asking(self::NOTES . '?other=1'));
        $exchange = $recorder->cassette()->exchanges[0];
        self::assertSame(48, $exchange->latencyMs);
        self::assertSame([['Authorization', 'Bearer [REDACTED:API_TOKEN]']], $exchange->request->headers());
        self::assertSame(self::NOTES . '?[REDACTED]=1', $exchange->request->url());
        $unnamed = new Recorder($slow, $clock)->knows(Secret::named('API_TOKEN', self::KEY));
        $unnamed->send(self::asking());
        $exchange = $unnamed->cassette()->exchanges[0];
        self::assertSame([['Authorization', 'Bearer [REDACTED]']], $exchange->request->headers());
        self::assertNull($exchange->latencyMs);
        $longer = new Recorder($slow, $clock)
            ->naming()
            ->knows(Secret::named('SHORT', 'ab'))
            ->knows(Secret::named('LONG', 'abc'));
        $longer->send(new Sent('GET', self::NOTES . '?abc&ab'));
        self::assertSame(
            self::NOTES . '?[REDACTED:LONG]&[REDACTED:SHORT]',
            $longer->cassette()->exchanges[0]->request->url(),
            'the longest secret is marked first, and every secret that was known',
        );
    }

    public function testATimeThatGoesBackOrPastWhat32BitsHoldIsNoLatency(): void
    {
        foreach ([-5 => 0, 0xFFFF_FFFF => 0xFFFF_FFFF, 0x1_0000_0000 => 0] as $step => $latency) {
            $clock = self::stopped();
            $moving = new Server(static function () use ($clock, $step): Response {
                $clock->advance($step);

                return self::answer('');
            });
            $recorder = new Recorder($moving, $clock)->timing();
            $recorder->send(new Sent('GET', self::NOTES));
            self::assertSame($latency, $recorder->cassette()->exchanges[0]->latencyMs, (string) $step);
        }
    }

    public function testALatencyIsInWholeMilliseconds(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00.999Z'));
        $recorder = new Recorder(new Server(static function () use ($clock): Response {
            $clock->advance(2);

            return self::answer('');
        }), $clock)->timing();
        $recorder->send(new Sent('GET', self::NOTES));
        self::assertSame(2, $recorder->cassette()->exchanges[0]->latencyMs, 'across a second');
    }

    public function testASecretThatSurvivesIsNotHandedOver(): void
    {
        $echoed = str_replace('-', '&#45;', self::KEY);
        $recorder = new Recorder(
            Server::scripted(self::answer($echoed)),
            self::stopped(),
        )->knows(Secret::of(self::KEY));
        $recorder->send(self::asking());
        $refusal = self::refusal($recorder);
        self::assertSame(['leak', ['exchange 0, in the body of the response']], [$refusal->kind, $refusal->places]);
        self::assertSame(
            "the cassette would hold a credential:\n- exchange 0, in the body of the response",
            $refusal->getMessage(),
        );
        self::assertStringNotContainsString(self::KEY, print_r($recorder, true));
        self::assertStringNotContainsString(self::KEY, var_export($recorder, true));
        $server = Server::scripted();
        self::assertSame(['inner' => $server], new Recorder($server)->__debugInfo());
    }

    public function testASecretGivenByNameIsOneMore(): void
    {
        $other = 'other-other-other';
        $recorder = new Recorder(Server::scripted(self::answer(self::KEY . $other)), self::stopped())
            ->knows(secret: Secret::of(self::KEY))
            ->knows(secret: Secret::of($other));
        $recorder->send(new Sent('GET', self::NOTES));
        $answer = $recorder->cassette()->exchanges[0]->answer;
        self::assertInstanceOf(Answered::class, $answer);
        self::assertSame('[REDACTED][REDACTED]', $answer->body()->bytes());
    }

    public function testACassetteIsOfWhenItsFirstRequestWasMade(): void
    {
        $clock = self::stopped();
        $began = $clock->now();
        $slow = new Server(static function () use ($clock): Response {
            $clock->advance(5000);

            return self::answer('');
        });
        $recorder = new Recorder($slow, $clock);
        $recorder->send(new Sent('GET', self::NOTES));
        $recorder->send(new Sent('GET', self::NOTES));
        $clock->advance(5000);
        self::assertEquals($began->setTime(8, 0), $recorder->cassette()->recordedAt);
    }

    public function testARequestNobodyHasAnAnswerForYetIsNotRecordedInTheOrderItWasMade(): void
    {
        // A client that waits for one answer while it asks for another.
        $recorder = new Recorder(Server::scripted(), self::stopped());
        $seen = new ArrayObject();
        $waiting = new Server(static function (Sent $request) use (&$recorder, $seen): Response {
            if ($request->method === 'POST') {
                $recorder->send(new Sent('GET', self::NOTES));
                $seen->exchangeArray(self::methods($recorder->cassette()));
            }

            return self::answer('');
        });
        $recorder = new Recorder($waiting, self::stopped());
        $empty = $recorder->cassette();
        self::assertSame([], $empty->exchanges);
        self::assertSame('2027-01-15T08:00:00.000000', $empty->recordedAt?->format('Y-m-d\TH:i:s.u'));
        $recorder->send(new Sent('post', self::NOTES, [], 'a'));
        self::assertSame(['GET'], $seen->getArrayCopy(), 'what is asked while another waits is recorded on its own');
        $recorded = $recorder->cassette();
        self::assertSame(['POST', 'GET'], self::methods($recorded));
        self::assertSame(Make::exposed(Body::of('a')), Make::exposed($recorded->exchanges[0]->request->body()));
    }

    /** @return list<string> the method of each request `cassette` holds */
    private static function methods(Cassette $cassette): array
    {
        return array_map(static fn(Exchange $exchange): string => $exchange->request->method, $cassette->exchanges);
    }

    public function testAFailureIsRecordedAsFarAsTheErrorSaysItGot(): void
    {
        $kinds = [
            [new HttpError(Unanswered::Unconnected, self::NOTES, 'no'), Unanswered::Unconnected],
            [new HttpError(Unanswered::Refused, self::NOTES, 'no'), Unanswered::Refused],
            [new RuntimeException('lost'), Unanswered::Broken],
            [new Error('wrong'), Unanswered::Broken],
        ];
        foreach ($kinds as [$error, $kind]) {
            $recorder = new Recorder(Server::scripted($error), self::stopped());
            self::assertSame(
                $error,
                self::failure(static fn(): Response => $recorder->send(new Sent('GET', self::NOTES))),
            );
            self::assertSame($kind, $recorder->cassette()->exchanges[0]->answer, $error->getMessage());
        }
    }

    public function testWhatTheClientDidNotKeepIsLeftOutAndWhatIsNoTextIsMadeText(): void
    {
        $recorder = new Recorder(
            Server::scripted(new Response(200, [['Content-Type', "b\xFF"]], null)),
            self::stopped(),
        );
        $recorder->send(new Sent('GET', self::NOTES . "?\xFF", [['X-A', "a\xFFb"]]));
        $exchange = $recorder->cassette()->exchanges[0];
        self::assertSame(self::NOTES . "?\u{FFFD}", $exchange->request->url());
        self::assertSame([['X-A', "a\u{FFFD}b"]], $exchange->request->headers());
        $answer = $exchange->answer;
        self::assertNotInstanceOf(Unanswered::class, $answer);
        self::assertSame([['Content-Type', "b\u{FFFD}"]], $answer->headers());
        self::assertSame(Make::exposed(Body::omitted(Omission::TooLong)), Make::exposed($answer->body()));
    }

    public function testAHeaderReceivedIsWrittenAsAFieldValueOrLeftOut(): void
    {
        $padded = new Response(200, [
            ['X-Note', '7 '],
            ['X-Padded', "\t a b \t"],
            ['X-Name', "Zo\u{eb}"],
            ['X-Control', "a\x01b"],
            ['X Spaced', 'c'],
            ['X-Blank', '  '],
            ['Content-Type', 'a/b'],
        ], '');
        $scrub = new Scrub();
        foreach (['X-Note', 'X-Padded', 'X-Name', 'X-Control', 'X Spaced', 'X-Blank'] as $name) {
            $scrub = $scrub->keeping($name);
        }
        $recorder = new Recorder(Server::scripted($padded), self::stopped())->scrubbing($scrub);
        $recorder->send(new Sent('GET', self::NOTES, [['Content-Type', 'a/b '], ['Date', "\0"]]));
        $made = $recorder->cassette();
        $exchange = $made->exchanges[0];
        self::assertSame([['Content-Type', 'a/b']], $exchange->request->headers());
        $answer = $exchange->answer;
        self::assertNotInstanceOf(Unanswered::class, $answer);
        self::assertSame(
            [['X-Note', '7'], ['X-Padded', 'a b'], ['X-Name', "Zo\u{eb}"], ['X-Blank', ''], ['Content-Type', 'a/b']],
            $answer->headers(),
        );
        self::assertEquals($made, Cassette::fromJson($made->toJson()));
    }

    public function testALoginAndAFragmentAreNotRecorded(): void
    {
        $recorder = new Recorder(Server::scripted(self::answer('')), self::stopped());
        $recorder->send(new Sent('GET', 'https://u:p@api.example/notes#top'));
        self::assertSame(self::NOTES, $recorder->cassette()->exchanges[0]->request->url());
    }

    public function testWhatNoReaderTakesIsRefused(): void
    {
        $recorder = new Recorder(
            Server::scripted(self::answer('')),
            self::stopped(),
        )->scrubbing(new Scrub()->atMost(0));
        $recorder->send(new Sent('GET', 'ftp://api.example/'));
        $refusal = self::refusal($recorder);
        self::assertSame(['format', []], [$refusal->kind, $refusal->places]);
        self::assertSame(
            'exchanges[0].request.url in the cassette is not an absolute URL without a login or a fragment',
            $refusal->getMessage(),
        );
        self::assertInstanceOf(ReadError::class, $refusal->getPrevious());
    }

    public function testTheMachineTellsTheTimeWhereNoClockIsGiven(): void
    {
        $before = time();
        $recorder = new Recorder(Server::scripted(self::answer('')));
        $recorder->send(new Sent('GET', self::NOTES));
        $at = $recorder->cassette()->recordedAt;
        self::assertNotNull($at);
        self::assertGreaterThanOrEqual($before, $at->getTimestamp());
        self::assertLessThanOrEqual(time(), $at->getTimestamp());
        self::assertSame('+00:00', $at->format('P'));
    }

    public function testWhatStrayedIsShownWithoutItsCredentials(): void
    {
        $replay = new Replay(Cassette::fromJson(Files::read(Files::repository(self::FILE))));
        $refused = self::unanswered($replay, new Sent('PUT', self::NOTES . '/token/' . self::KEY));
        self::assertSame([Unanswered::Refused, 'the cassette holds no answer to it'], [
            $refused->unanswered,
            $refused->reason,
        ]);
        $strayed = self::strayed($replay);
        self::assertSame(
            "what was asked is not what the cassette holds\n"
            . "- asked, and not recorded: PUT https://api.example/notes/token/[REDACTED]\n"
            . "- recorded, and not asked: GET https://api.example/notes (exchange 0)\n"
            . '- recorded, and not asked: GET https://api.example/notes (exchange 1)',
            $strayed->getMessage(),
        );
        self::assertSame(['PUT https://api.example/notes/token/[REDACTED]'], $strayed->unmatched);
        self::assertSame(
            [[0, 'GET https://api.example/notes'], [1, 'GET https://api.example/notes']],
            $strayed->unused,
        );
    }

    public function testAReplayAnswersWithEveryHeaderAndNoBodyWhereNoneWasKept(): void
    {
        $cassette = new Cassette([
            Make::exchange(Make::asked(self::NOTES), new Answered(
                200,
                [],
                Body::omitted(Omission::TooLong),
            )),
            Make::exchange(Make::asked(self::NOTES), Make::answered(201, 'x', Make::headers(
                'Set-Cookie: a=1',
                'Set-Cookie: b=2',
            ))),
        ]);
        $replay = new Replay($cassette);
        self::assertNull($replay->send(new Sent('GET', self::NOTES))->body());
        $cookies = $replay->send(new Sent('get', self::NOTES));
        self::assertSame([201, [['Set-Cookie', 'a=1'], ['Set-Cookie', 'b=2']], 'x'], [
            $cookies->status,
            $cookies->headers(),
            $cookies->body(),
        ]);
        $replay->finish();
    }

    public function testAReplayThatRepeatsAnswersAgainAndAsksForNothing(): void
    {
        $cassette = new Cassette([
            Make::exchange(Make::asked(self::NOTES), Make::answered(200, 'a')),
            Make::exchange(Make::asked(self::NOTES . '/b'), Make::answered(200, 'b')),
        ]);
        $replay = new Replay($cassette)->repeating();
        self::assertSame('a', $replay->send(new Sent('GET', self::NOTES))->body());
        self::assertSame('a', $replay->send(new Sent('GET', self::NOTES))->body());
        $replay->finish();
        $strict = new Replay($cassette);
        $strict->send(new Sent('GET', self::NOTES));
        self::unanswered($strict, new Sent('GET', self::NOTES));
        $strayed = self::strayed($strict);
        self::assertSame(['GET https://api.example/notes'], $strayed->unmatched);
        self::assertSame([[1, 'GET https://api.example/notes/b']], $strayed->unused);
    }

    public function testARepeatedAnswerIsTheLastThatFits(): void
    {
        $cassette = new Cassette([
            Make::exchange(Make::asked(self::NOTES), Make::answered(200, 'a')),
            Make::exchange(Make::asked(self::NOTES), Make::answered(200, 'b')),
        ]);
        $replay = new Replay($cassette)->repeating();
        $bodies = array_map(static fn(): ?string => $replay->send(new Sent('GET', self::NOTES))->body(), [1, 2, 3]);
        self::assertSame(['a', 'b', 'b'], $bodies);
    }

    public function testAMethodIsWrittenInCapitalsWhereItIsAStandardOne(): void
    {
        $methods = [
            'get' => 'GET',
            'post' => 'POST',
            'patch' => 'PATCH',
            'Delete' => 'DELETE',
            'propfind' => 'propfind',
        ];
        foreach ($methods as $given => $sent) {
            self::assertSame($sent, new Sent($given, self::NOTES)->method);
        }
    }

    public function testWhatIsSentAndReceivedIsShownWithoutItsSecrets(): void
    {
        $sent = new Sent('GET', 'https://u:' . self::KEY . '@api.example/', [['Authorization', self::KEY]], self::KEY);
        $shown = print_r($sent, true);
        self::assertStringNotContainsString(self::KEY, $shown);
        self::assertStringContainsString('Authorization', $shown);
        self::assertStringContainsString('15 bytes', $shown);
        $received = print_r(new Response(200, [['Set-Cookie', self::KEY]], self::KEY), true);
        self::assertStringNotContainsString(self::KEY, $received);
        self::assertStringContainsString('15 bytes', $received);
        self::assertStringContainsString('longer than was read', print_r(new Response(200, [], null), true));
    }

    /**
     * A request with what the code under test sends.
     *
     * @param list<array{string, string}> $headers
     */
    private static function request(string $url, string $body = '', string $method = 'GET', array $headers = []): Sent
    {
        return new Sent($method, $url, $headers, $body);
    }

    public function testAUrlAndABodyAreComparedByWhatTheySay(): void
    {
        $recorded = Make::asked(
            'https://api.example/notes/1?a=b%20c&d=1',
            body: Body::of('{"a":[1,"x[REDACTED]"],"b":"[REDACTED]","c":"d"}'),
        );
        $same = new Matching()->path('/notes/{id}')->query(['a']);
        $cases = [
            ['/notes/2?a=b+c', '{"c":"d","b":[],"a":[1,"xy"]}', true],
            ['/notes/2?a=b', '{"c":"d","b":[],"a":[1,"xy"]}', false],
            ['/notes/2?a=b+c&a=b+c', '{"c":"d","b":[],"a":[1,"xy"]}', false],
            ['/notes?a=b+c', '{"c":"d","b":[],"a":[1,"xy"]}', false],
            ['/notes/2?a=b+c', '{"c":"d","b":[],"a":[1,"xy",2]}', false],
            ['/notes/2?a=b+c', '{"c":"d","b":[],"a":[2,"xy"]}', false],
            ['/notes/2?a=b+c', '{"c":"d","b":[],"e":[1,"xy"]}', false],
            ['/notes/2?a=b+c', '{"c":1,"b":[],"a":[1,"xy"]}', false],
            ['/notes/2?a=b+c', '{"c":"d","b":[],"a":[1,"xy"],"e":1}', false],
            ['/notes/2?a=b+c', '{"c":"d","b":[],"a":{"0":1,"1":"xy"}}', false],
            ['/notes/2?a=b+c', '{"c":"d","b":[],"a":[1,2]}', false],
            ['/notes/2?a=b+c', '["c"]', false],
            ['/notes/2?a=b+c', 'x', false],
        ];
        foreach ($cases as [$url, $body, $matches]) {
            $request = self::request("https://api.example{$url}", $body);
            self::assertSame($matches, $same->matches($recorded, $request), "{$url} {$body}");
        }
        $whole = 'https://api.example/notes/1?a=b%20c&d=1';
        self::assertTrue(new Matching()->matches($recorded, self::request($whole, '{"c":"d","b":1,"a":[1,"x"]}')));
        self::assertFalse(
            new Matching()->matches($recorded, self::request($whole, '{"c":"d","b":1,"a":[1,"x"]}', 'POST')),
        );
        $valued = Make::asked(self::NOTES, body: Body::of('{"a":1,"b":null,"c":1.0}'));
        self::assertTrue(new Matching()->matches($valued, self::request(self::NOTES, '{"c":1.0,"b":null,"a":1}')));
        self::assertFalse(new Matching()->matches($valued, self::request(self::NOTES, '{"c":1.0,"b":false,"a":1}')));
        self::assertFalse(new Matching()->matches($valued, self::request(self::NOTES, '{"c":1.0,"b":null,"d":1}')));
        self::assertFalse(
            new Matching()->matches($valued, self::request(self::NOTES, '{"c":1,"b":null,"a":1}')),
            'a float is no integer',
        );
    }

    public function testATemplateIsNoPrefixAndAPathIsNoOther(): void
    {
        $recorded = Make::asked('https://api.example/a/1');
        $cases = [
            ['/a/{id}', '/a/2', true],
            ['/a/{id}', '/a/2/b', false],
            ['/a/{id}', '/a/', false],
            ['/a/{id}', '/a/%2E', false],
            ['/a/x{id}', '/a/x2', false],
            ['/b/{id}', '/a/2', false],
            ['/{a}/{id}', '/b/2', true],
        ];
        foreach ($cases as [$template, $path, $fitting]) {
            $request = self::request("https://api.example{$path}");
            self::assertSame(
                $fitting,
                new Matching()->path($template)->matches($recorded, $request),
                "{$template} {$path}",
            );
        }
        self::assertTrue(
            new Matching()->path('/x')->path('/a/{id}')->matches($recorded, self::request('https://api.example/a/2')),
        );
        self::assertTrue(
            new Matching()->matches(Make::asked('https://api.example'), self::request('https://api.example/')),
        );
        self::assertTrue(new Matching()->matches(Make::asked('/a'), self::request('/a')));
        self::assertFalse(
            new Matching()->matches(Make::asked('https://api.example/a'), self::request('https://other.example/a')),
        );
        self::assertTrue(
            new Matching()->matches(Make::asked('https://api.example/a'), self::request('https://u:p@api.example/a#b')),
        );
        $asked = Make::asked('https://api.example/a?b');
        self::assertFalse(new Matching()->matches($asked, self::request('https://api.example/a?c')));
        self::assertTrue(new Matching()->query([])->matches($asked, self::request('https://api.example/a?c')));
    }

    public function testAHeaderIsComparedWhereTheTestSaysSoEveryValueOfIt(): void
    {
        $recorded = Make::asked(self::NOTES, Make::headers('Accept: a', 'accept: b', 'X: [REDACTED]'));
        $matching = new Matching()->header('ACCEPT')->header('x');
        self::assertTrue(
            $matching->matches(
                $recorded,
                self::request(self::NOTES, headers: [['accept', 'a'], ['Accept', 'b'], ['x', 'y']]),
            ),
        );
        self::assertFalse(
            $matching->matches($recorded, self::request(self::NOTES, headers: [['accept', 'a'], ['x', 'y']])),
        );
        self::assertFalse(
            $matching->matches(
                $recorded,
                self::request(self::NOTES, headers: [['accept', 'b'], ['accept', 'a'], ['x', 'y']]),
            ),
        );
        self::assertFalse(
            $matching->matches($recorded, self::request(self::NOTES, headers: [['accept', 'a'], ['accept', 'b']])),
        );
        self::assertTrue(new Matching()->matches($recorded, self::request(self::NOTES, headers: [])));
    }

    public function testATestMayCompareBodiesItselfAndABodyThatIsNoTextIsComparedAsItIs(): void
    {
        $recorded = Make::asked(self::NOTES);
        $first = new Matching()->body(
            static fn(Body $held, string $body): bool => $held->bytes() === '' && str_starts_with($body, 'a'),
        );
        self::assertTrue($first->matches($recorded, self::request(self::NOTES, 'abc')));
        self::assertFalse($first->matches($recorded, self::request(self::NOTES, 'bc')));
        $more = $first->path('/a')->header('x')->query(['q']);
        self::assertTrue($more->matches($recorded, self::request(self::NOTES, 'abc')));
        $binary = Make::asked(self::NOTES, body: Body::of("\xFF[REDACTED]"));
        self::assertTrue(new Matching()->matches($binary, self::request(self::NOTES, "\xFF[REDACTED]")));
        self::assertFalse(new Matching()->matches($binary, self::request(self::NOTES, "\xFFa")));
        $text = Make::asked(self::NOTES, body: Body::of('[REDACTED]'));
        self::assertFalse(new Matching()->matches($text, self::request(self::NOTES, "\xFF")));
        $left = Make::asked(self::NOTES, body: Body::omitted(Omission::TooLong));
        self::assertTrue(new Matching()->matches($left, self::request(self::NOTES, "\xFF")));
        self::assertFalse(new Matching()->matches(Make::asked(self::NOTES), self::request(self::NOTES, "\xFF")));
    }

    public function testAMatchingIsChangedOnlyWhereItIsCopied(): void
    {
        $matching = new Matching();
        $matching->path('/a/{id}')->header('x')->query([])->body(static fn(): bool => false);
        $matching->header('x');
        $matching->query([]);
        $matching->body(static fn(): bool => false);
        self::assertEquals(new Matching(), $matching);
    }
}
