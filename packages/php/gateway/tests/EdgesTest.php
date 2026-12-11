<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use DateTimeImmutable;
use LogicException;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Gateway\Discord\Effect as DiscordEffect;
use Lunarlight\Gateway\Discord\Identify;
use Lunarlight\Gateway\Discord\Resumable;
use Lunarlight\Gateway\Discord\Session as DiscordSession;
use Lunarlight\Gateway\Discord\Settings as DiscordSettings;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Internal\Time as Instants;
use Lunarlight\Gateway\Limits;
use Lunarlight\Gateway\Slack\Effect as SlackEffect;
use Lunarlight\Gateway\Slack\Session as SlackSession;
use Lunarlight\Gateway\Slack\Settings as SlackSettings;
use Lunarlight\Http\Response;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/** Each bound at its edge, and each step of a session where it tells one answer from another. */
final class EdgesTest extends TestCase
{
    private const string OPENED = '{"ok":true,"url":"wss://a.slack.com/link"}';

    public function testADiscordFrameWithoutWhatItNeedsIsMalformedAtItsStart(): void
    {
        $session = self::discord();
        $session->start(Time::at(0));
        foreach (['{"d":1}', '{"op":0}'] as $frame) {
            $error = self::refusal(static fn() => $session->received(Time::at(1), $frame));
            self::assertSame(['malformed', 0], [$error->kind(), $error->offset], $frame);
        }
    }

    public function testADiscordSessionTakesEveryCloseCodeAndOpcodeThereIs(): void
    {
        self::assertSame([], self::held()->closed(Time::at(20), 0));
        self::assertSame([], self::held()->closed(Time::at(20), 0xFFFF));
        $session = self::held();
        self::assertSame('{"op":0,"d":{}}', $session->send(Time::at(20), 0, '{}')[0]->frame?->expose());
        self::assertSame('{"op":255,"d":{}}', $session->send(Time::at(20), 255, '{}')[0]->frame?->expose());
    }

    public function testADiscordFrameIsSentUpToItsMostBytes(): void
    {
        // `{"op":3,"d":` and `}` around the data make 13 bytes.
        $longest = '"' . str_repeat('x', DiscordSession::MOST_PAYLOAD_BYTES - 15) . '"';
        self::assertSame(
            DiscordSession::MOST_PAYLOAD_BYTES,
            \strlen((string) self::held()->send(Time::at(20), 3, $longest)[0]->frame?->expose()),
        );
        self::assertSame(
            'oversized',
            DiscordTest::kindOf(static fn() => self::held()->send(Time::at(20), 3, '"x' . substr($longest, 1))),
        );
    }

    public function testTheDiscordRateLimitWaitsForTheFrameThatMustLeaveTheWindow(): void
    {
        // Three frames of the window are held back for beats every 41.25 seconds. The
        // identification went at 0 and a beat Discord asked for at 1 second.
        $session = self::held();
        $session->received(Time::at(1000), '{"op":1}');
        for ($sent = 0; $sent < 115; ++$sent) {
            $session->send(Time::at(2000), 3, '{}');
        }
        self::assertSame('limited', DiscordTest::kindOf(static fn() => $session->send(Time::at(2000), 3, '{}')));
        // A beat more fills the window past the room the caller has: two frames must leave it,
        // the second at 61 seconds, and a wait of part of a millisecond is a whole one.
        $session->received(Time::at(3000), '{"op":1}');
        $error = self::refusal(static fn() => $session->send(Time::at(4000)->setMicrosecond(999), 3, '{}'));
        self::assertSame(['limited', 57_000], [$error->kind(), $error->wait]);
    }

    public function testAFrameLeavesTheDiscordWindowTheMomentItIsAWindowOld(): void
    {
        $session = self::held();
        for ($sent = 0; $sent < 116; ++$sent) {
            $session->send(Time::at(1000), 3, '{}');
        }
        self::assertSame('limited', DiscordTest::kindOf(static fn() => $session->send(Time::at(59_999), 3, '{}')));
        self::assertCount(1, $session->send(Time::at(60_000), 3, '{}'));
    }

    public function testADiscordSessionShowsItsSessionIdRedacted(): void
    {
        self::assertSame('[REDACTED]', self::held()->__debugInfo()['sessionId']);
        self::assertSame('none', self::discord()->__debugInfo()['sessionId']);
    }

    public function testADiscordSessionNotGreetedInTimeResumes(): void
    {
        $session = self::held();
        $session->closed(Time::at(20));
        $session->tick(self::deadline($session));
        self::assertEquals(
            [DiscordEffect::close(DiscordSession::RESUMING_CLOSE)],
            $session->tick(self::deadline($session)),
        );
        $session->tick(self::deadline($session));
        $frame = $session->received(self::deadline($session), '{"op":10}')[0]->frame?->expose();
        self::assertStringStartsWith('{"op":6,', (string) $frame);
    }

    public function testADiscordSessionResumesAtTheAddressOnlyUntilItIsGreeted(): void
    {
        $left = new Resumable(Secret::of('s'), 0, 'wss://resume.discord.gg/');
        self::assertSame(0, $left->sequence());
        $session = DiscordSession::resumeFrom(
            Secret::of('t'),
            self::identify(),
            new DiscordSettings(),
            DiscordTest::none(),
            $left,
        );
        self::assertSame('wss://resume.discord.gg/?v=10&encoding=json', $session->url());
        $session->start(Time::at(0));
        $session->received(Time::at(1), '{"op":10}');
        self::assertSame(DiscordSession::GATEWAY, $session->url());
    }

    public function testADiscordSessionIdentifiesAfreshWhereItWasTakenUpBeforeItWasGreeted(): void
    {
        $session = self::discord();
        $session->start(Time::at(0));
        $session->received(Time::at(1), '{"op":0,"s":5,"t":"READY","d":{"session_id":"x"}}');
        $frame = $session->received(Time::at(2), '{"op":10}')[0]->frame?->expose();
        self::assertStringStartsWith('{"op":2,', (string) $frame);
        self::assertSame([null, null], [$session->sessionId(), $session->sequence()]);
    }

    public function testADiscordSessionIsReadyOnlyOnceDiscordTakesItUp(): void
    {
        $session = self::discord();
        $session->start(Time::at(0));
        $session->received(Time::at(1), '{"op":10}');
        $session->received(Time::at(2), '{"op":0,"s":1,"t":"GUILD_CREATE","d":{}}');
        self::assertSame('not_ready', DiscordTest::kindOf(static fn() => $session->send(Time::at(3), 3, '{}')));
        $session->received(Time::at(4), '{"op":0,"s":2,"t":"RESUMED","d":{}}');
        self::assertCount(1, $session->send(Time::at(5), 3, '{}'));
    }

    public function testAnInvalidSessionThatSaysNothingIsStartedAfresh(): void
    {
        $session = self::held();
        self::assertEquals(
            [DiscordEffect::close(DiscordSession::ENDING_CLOSE)],
            $session->received(Time::at(20), '{"op":9}'),
        );
        self::assertNull($session->resumable());
    }

    public function testADiscordGatewayGivesItsQueryToWhereTheSessionResumes(): void
    {
        $settings = new DiscordSettings()->gateway('wss://gateway.discord.gg/?v=9');
        self::assertSame('v=9', $settings->query);
        $left = new Resumable(Secret::of('s'), 1, 'wss://resume.discord.gg/');
        self::assertSame(
            'wss://resume.discord.gg/?v=9',
            DiscordSession::resumeFrom(Secret::of('t'), self::identify(), $settings, null, $left)->url(),
        );
    }

    public function testSettingsAreNewEachTimeAndLeaveTheOldAsTheyWere(): void
    {
        $discord = new DiscordSettings();
        $backoff = new Backoff(1, 2, false);
        $limits = new Limits()->bytes(1)->depth(1);
        foreach ([
            $discord->domains(
                ['example.com'],
            ), $discord->backoff($backoff), $discord->helloWithin(5), $discord->limits($limits),
        ] as $changed) {
            self::assertNotSame($discord, $changed);
        }
        self::assertSame([['discord.gg'], DiscordSession::HELLO_WITHIN * 1000], [$discord->domains, $discord->hello]);
        $slack = new SlackSettings();
        foreach ([
            $slack->api(
                'https://p.example',
            ), $slack->domains(['example.com']), $slack->backoff($backoff), $slack->helloWithin(5),
            $slack->renewBefore(5), $slack->limits($limits),
        ] as $changed) {
            self::assertNotSame($slack, $changed);
        }
        self::assertSame(
            [SlackSession::API . '/', ['slack.com'], SlackSession::RENEW_BEFORE * 1000],
            [$slack->api, $slack->domains, $slack->renew],
        );
        $none = new Limits()->bytes(0)->depth(0);
        self::assertSame([0, 0], [$none->mostBytes(), $none->mostDepth()]);
        $bytes = new Limits()->bytes(5);
        self::assertSame([5, 128], [$bytes->mostBytes(), $bytes->mostDepth()]);
        $deep = new Limits()->depth(5);
        self::assertSame([4 * 1024 * 1024, 5], [$deep->mostBytes(), $deep->mostDepth()]);
    }

    public function testTimeHoldsToItsEdges(): void
    {
        $farthest = 8_640_000_000_000;
        self::assertSame($farthest * 1_000_000, Instants::micros(DateTimeImmutable::createFromTimestamp($farthest)));
        self::assertSame(
            -$farthest * 1_000_000 + 5,
            Instants::micros(DateTimeImmutable::createFromTimestamp(-$farthest)->setMicrosecond(5)),
        );
        self::assertSame(Instants::LAST, Instants::later(Instants::LAST - 10, 20));
        self::assertSame(Instants::LAST - 10, Instants::later(Instants::LAST - 30, 20));
        self::assertSame(Instants::LAST, Instants::later(PHP_INT_MAX - 5, 10));
        self::assertSame(Instants::LAST, Instants::named(253_402_207_201.0));
        self::assertSame(1_500_000, Instants::named(1.5));
        self::assertSame(0, Instants::chosen(0, 'a wait'));
        self::assertSame(Backoff::MOST * 1000, Instants::chosen(Backoff::MOST, 'a wait'));
    }

    public function testSlackIsWaitedForAsLongAsARetryAfterOfTheMostCharactersSays(): void
    {
        $longest = '1.' . str_repeat('5', 62);
        self::assertSame(1555, self::askedAgain(new Response(429, [['Retry-After', " {$longest}\t"]], '')));
        self::assertSame(1000, self::askedAgain(new Response(429, [['Retry-After', "{$longest}5"]], '')));
    }

    public function testSlackIsReadOnlyWhereItSucceeded(): void
    {
        self::assertNull(self::askedAgain(new Response(299, [], self::OPENED)));
        self::assertSame(1000, self::askedAgain(new Response(500, [], self::OPENED)));
        self::assertSame(
            1000,
            self::askedAgain(new Response(200, [], '{"ok":false,"error":"fatal_error","url":"wss://a.slack.com/"}')),
        );
        $nested = static fn(int $depth): string => '{"ok":true,"url":"wss://a.slack.com/","n":'
            . str_repeat('[', $depth - 1) . str_repeat(']', $depth - 1) . '}';
        self::assertNull(self::askedAgain(new Response(200, [], $nested(16))));
        self::assertSame(1000, self::askedAgain(new Response(200, [], $nested(17))));
    }

    public function testAGreetingOnTheHeldSlackConnectionKeepsIt(): void
    {
        $session = self::greeted();
        $session->tick(Time::at(300_010));
        $session->answered(Time::at(300_020), new Response(200, [], '{"ok":true,"url":"wss://b.slack.com/"}'));
        self::assertEquals([SlackEffect::hello(null)], $session->received(Time::at(300_030), 1, '{"type":"hello"}'));
        self::assertSame(
            ['live' => 1, 'fresh' => 2],
            array_intersect_key($session->__debugInfo(), ['live' => 0, 'fresh' => 0]),
        );
    }

    public function testASlackSessionAsksForTheNextConnectionOnce(): void
    {
        $session = self::greeted();
        self::assertCount(1, $session->tick(Time::at(300_010)));
        self::assertNull($session->deadline());
        self::assertSame([], $session->tick(Time::at(400_000)));
        self::assertSame(
            ['token' => '[REDACTED]', 'state' => 'idle', 'live' => null, 'fresh' => null],
            new SlackSession(Secret::of('x'))->__debugInfo(),
        );
    }

    public function testASlackConnectionNotGreetedIsClosedAndAskedForAgainAtOnceWithNoWait(): void
    {
        $session = new SlackSession(
            Secret::of('x'),
            new SlackSettings()->backoff(new Backoff(0, 0, false)),
            DiscordTest::none(),
        );
        $session->start();
        $session->answered(Time::at(0), new Response(200, [], self::OPENED));
        self::assertEquals(
            [SlackEffect::close(1, SlackSession::CLOSE), SlackEffect::open($session->opening())],
            $session->tick(Time::at(10_000)),
        );
    }

    public function testASlackConnectionIsRenewedNoSoonerThanHalfwayThroughItsLifetime(): void
    {
        $session = new SlackSession(Secret::of('x'), new SlackSettings()->renewBefore(500_000), DiscordTest::none());
        $session->start();
        $session->answered(Time::at(0), new Response(200, [], self::OPENED));
        $session->received(Time::at(10), 1, '{"type":"hello","debug_info":{"approximate_connection_time":600}}');
        self::assertEquals(Time::at(300_010), $session->deadline());
    }

    /** @return iterable<string, array{object}> */
    public static function sessions(): iterable
    {
        yield 'discord' => [new DiscordSession(Secret::of('sekrit'), self::identify())];
        yield 'slack' => [new SlackSession(Secret::of('sekrit'))];
    }

    /** A session holds its token, so it is neither serialised nor made from a serialised text. */
    #[DataProvider('sessions')]
    public function testASessionIsNeitherSerialisedNorUnserialised(object $session): void
    {
        try {
            serialize($session);
            self::fail('a session was serialised');
        } catch (LogicException $error) {
            self::assertStringStartsWith('a session is not serialised: ', $error->getMessage());
        }
        $this->expectException(LogicException::class);
        $this->expectExceptionMessage('a session is not unserialised: make it with new Session');
        unserialize('O:' . \strlen($session::class) . ':"' . $session::class . '":0:{}');
    }

    private static function identify(): Identify
    {
        return Identify::of(513)->properties('linux', 'bot', 'bot');
    }

    private static function discord(): DiscordSession
    {
        return new DiscordSession(Secret::of('t'), self::identify(), null, DiscordTest::none());
    }

    /** A Discord session connected, greeted with a beat every 41.25 seconds at 0, and taken up at 10 milliseconds. */
    private static function held(): DiscordSession
    {
        $session = self::discord();
        $session->start(Time::at(0));
        $session->received(Time::at(0), '{"op":10,"d":{"heartbeat_interval":41250}}');
        $session->received(Time::at(10), '{"op":0,"s":1,"t":"READY","d":{"session_id":"session"}}');

        return $session;
    }

    private static function deadline(DiscordSession $session): DateTimeImmutable
    {
        return $session->deadline() ?? throw new RuntimeException('no deadline');
    }

    /** A Slack session greeted on its first connection, which is to last ten minutes. */
    private static function greeted(): SlackSession
    {
        $session = new SlackSession(Secret::of('x'), null, DiscordTest::none());
        $session->start();
        $session->answered(Time::at(0), new Response(200, [], self::OPENED));
        $session->received(Time::at(10), 1, '{"type":"hello","debug_info":{"approximate_connection_time":600}}');

        return $session;
    }

    /** When a Slack session that was answered `answer` asks again, in milliseconds, or null where it connected. */
    private static function askedAgain(Response $answer): ?int
    {
        $session = new SlackSession(Secret::of('x'), null, DiscordTest::none());
        $session->start();
        $connected = $session->answered(Time::at(0), $answer) !== [];

        return $connected ? null : (int) ($session->deadline()?->format('Uv') ?? -1);
    }

    private static function refusal(callable $call): GatewayError
    {
        try {
            $call();
        } catch (GatewayError $error) {
            return $error;
        }
        self::fail('it was not refused');
    }
}
