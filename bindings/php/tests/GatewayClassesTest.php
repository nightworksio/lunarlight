<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Fiber;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Gateway\Discord;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Limits;
use Lunarlight\Gateway\LostKind;
use Lunarlight\Gateway\Reason;
use Lunarlight\Gateway\Slack;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HostNameError;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Response;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Draws;
use Lunarlight\Tests\Support\Millis;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Random\Engine;
use Random\Randomizer;
use ReflectionClass;
use RuntimeException;
use TypeError;
use ValueError;

/**
 * The extension's gateway classes beyond what the vectors ask: the constants, each value a session
 * is made with and each it tells, every effect's parts, what a refusal says of why, and what is no
 * argument at all.
 */
final class GatewayClassesTest extends TestCase
{
    /** Discord's greeting, which names how often to beat. */
    private const string HELLO = '{"op": 10, "d": {"heartbeat_interval": 41250}}';

    /** What Discord says as it takes a session up. */
    private const string TAKEN_UP = '{"session_id": "s-1",'
        . ' "resume_gateway_url": "wss://gateway-us-east1-b.discord.gg"}';

    /** Discord taking a session up, its first event. */
    private const string READY = '{"op": 0, "s": 1, "t": "READY", "d": ' . self::TAKEN_UP . '}';

    /** Where Slack says a connection is to be had. */
    private const string ADDRESS = 'wss://wss-primary.slack.com/link/?ticket=abc&app_id=A1';

    public function testTheConstantsAreTheCrates(): void
    {
        $crate = Tables::of('gateway');
        self::assertIsArray($crate['LIMITS']);
        self::assertIsArray($crate['discord']);
        self::assertIsArray($crate['slack']);
        self::assertSame(
            [$crate['LIMITS']['bytes'], $crate['LIMITS']['depth']],
            [Limits::MOST_BYTES, Limits::MOST_DEPTH],
        );
        $discord = ['GATEWAY', 'DOMAIN', 'MOST_SENT', 'RATE_WINDOW', 'MOST_PAYLOAD_BYTES', 'RESUMING_CLOSE',
            'ENDING_CLOSE', 'HELLO_WITHIN'];
        // Read as the extension registers them, where an analysis would read the stub's. The order
        // they are registered in is no part of the class, so both sides are held by name.
        self::assertSame(
            self::named($crate['discord'], $discord),
            self::named(new ReflectionClass(Discord\Session::class)->getConstants(), $discord),
        );
        self::assertCount(\count($discord), new ReflectionClass(Discord\Session::class)->getConstants());
        $slack = ['API', 'DOMAIN', 'MOST_ANSWER_BYTES', 'CLOSE', 'HELLO_WITHIN', 'RENEW_BEFORE',
            'MOST_LIFETIME'];
        self::assertSame(
            self::named($crate['slack'], $slack),
            self::named(new ReflectionClass(Slack\Session::class)->getConstants(), $slack),
        );
        self::assertCount(\count($slack), new ReflectionClass(Slack\Session::class)->getConstants());
        self::assertSame(
            [
                'unreadable', 'too_large', 'too_deep', 'repeated', 'malformed', 'closed', 'disabled', 'refused',
                'unreachable', 'outside', 'bad_url', 'bad_token', 'bad_agent', 'not_ready', 'bad_payload',
                'oversized', 'reserved', 'limited',
            ],
            array_column(Reason::cases(), 'value'),
        );
        self::assertSame(
            [
                'unopened', 'broke_off', 'closed', 'silent', 'ungreeted', 'unacknowledged', 'asked', 'invalid',
                'unanswered', 'unaddressed',
            ],
            array_column(LostKind::cases(), 'value'),
        );
        self::assertSame(
            ['connect', 'send', 'close', 'dispatch', 'lost', 'stop'],
            array_column(Discord\Act::cases(), 'value'),
        );
        self::assertSame(
            ['open', 'connect', 'send', 'close', 'hello', 'envelope', 'lost', 'stop'],
            array_column(Slack\Act::cases(), 'value'),
        );
    }

    public function testLimitsHoldWhatTheyAreGivenAndTheirOwnOtherwise(): void
    {
        $limits = new Limits();
        self::assertSame([Limits::MOST_BYTES, Limits::MOST_DEPTH], [$limits->mostBytes(), $limits->mostDepth()]);
        $set = $limits->bytes(64)->depth(3);
        self::assertSame([64, 3], [$set->mostBytes(), $set->mostDepth()]);
        self::assertSame(Limits::MOST_BYTES, $limits->mostBytes());
    }

    public function testABotNamesItselfAsItIsTold(): void
    {
        $identify = new Discord\Identify(33281);
        self::assertSame(33281, $identify->intents);
        self::assertNull($identify->shard(2, 2));
        $named = $identify->properties('linux', 'my-bot', 'my-device')->shard(1, 2);
        self::assertInstanceOf(Discord\Identify::class, $named);
        $session = self::discord(identify: $named);
        $session->start(Millis::at(0));
        [$identified] = $session->received(Millis::at(100), self::HELLO);
        self::assertSame(
            [
                'op' => 2,
                'd' => [
                    'token' => 'discord-bot-token',
                    'intents' => 33281,
                    'properties' => ['os' => 'linux', 'browser' => 'my-bot', 'device' => 'my-device'],
                    'shard' => [1, 2],
                ],
            ],
            json_decode((string) $identified->frame()?->expose(), true, flags: JSON_THROW_ON_ERROR),
        );
    }

    public function testADiscordSessionTellsEachEffectAndWhereItStands(): void
    {
        $session = self::discord(random: new Randomizer(new Draws([32768])));
        self::assertNull($session->deadline());
        self::assertSame(Discord\Session::GATEWAY, $session->url());
        self::assertSame([null, null, null, null, false], [
            $session->sequence(), $session->sessionId(), $session->resumable(), $session->beatEvery(),
            $session->takenUp(),
        ]);
        [$connect] = $session->start(Millis::at(0));
        self::assertSame(
            [Discord\Act::Connect, Discord\Session::GATEWAY, null, null, null, null, null, null],
            [
                $connect->act, $connect->url, $connect->code, $connect->dispatch, $connect->lost, $connect->wait,
                $connect->error, $connect->frame(),
            ],
        );
        self::assertSame(20000, Millis::of($session->deadline()));
        [$identified] = $session->received(Millis::at(100), self::HELLO);
        self::assertSame([Discord\Act::Send, null], [$identified->act, $identified->url]);
        // The first beat falls at half the interval, as the draw of 32768 says.
        self::assertSame([41250, false, 20725], [
            $session->beatEvery(), $session->takenUp(), Millis::of($session->deadline()),
        ]);
        [$ready] = $session->received(Millis::at(200), self::READY);
        $dispatch = $ready->dispatch;
        self::assertInstanceOf(Discord\Dispatch::class, $dispatch);
        self::assertSame(
            [Discord\Act::Dispatch, 'READY', 1, self::TAKEN_UP],
            [$ready->act, $dispatch->name, $dispatch->sequence, $dispatch->data()],
        );
        self::assertSame(
            [1, 's-1', true],
            [$session->sequence(), $session->sessionId()?->expose(), $session->takenUp()],
        );
        $resumable = $session->resumable();
        self::assertInstanceOf(Discord\Resumable::class, $resumable);
        self::assertSame(
            ['s-1', 1, 'wss://gateway-us-east1-b.discord.gg/'],
            [$resumable->sessionId()->expose(), $resumable->sequence, $resumable->url],
        );
        [$sent] = $session->send(Millis::at(300), 3, '{"status":"idle"}');
        self::assertSame('{"op":3,"d":{"status":"idle"}}', $sent->frame()?->expose());
        [$closed] = $session->suspend();
        self::assertSame([Discord\Act::Close, Discord\Session::RESUMING_CLOSE], [$closed->act, $closed->code]);
        self::assertSame([], $session->stop());
    }

    public function testADiscordSessionSaysWhyItLostAConnectionAndWhyItStopped(): void
    {
        $session = self::discord();
        $session->start(Millis::at(0));
        [$lost] = $session->closed(Millis::at(100), 1011);
        self::assertSame([Discord\Act::Lost, 1000, null], [$lost->act, $lost->wait, $lost->url]);
        $why = $lost->lost;
        self::assertNotNull($why);
        self::assertSame(
            [LostKind::Closed, 1011, null, null, null],
            [$why->kind, $why->code, $why->status, $why->said, $why->unanswered],
        );
        // The end of a connection while none is open changes nothing.
        self::assertSame([], $session->closed(Millis::at(150)));
        $session->tick(Millis::at(1100));
        [$unhelped] = $session->closed(Millis::at(1200), 4014);
        $error = $unhelped->error;
        self::assertInstanceOf(GatewayError::class, $error);
        self::assertSame(
            [Discord\Act::Stop, Reason::Closed, 'closed', 4014, null, null, null, null],
            [
                $unhelped->act, $error->reason, $error->kind(), $error->closeCode, $error->status, $error->said,
                $error->offset, $error->retryAfter,
            ],
        );
        self::assertNull($session->deadline());
    }

    public function testADiscordSessionThatStopsClosesWithTheCodeThatEndsIt(): void
    {
        $session = self::discord();
        $session->start(Millis::at(0));
        $session->received(Millis::at(10), self::HELLO);
        [$closed] = $session->stop();
        self::assertSame([Discord\Act::Close, Discord\Session::ENDING_CLOSE], [$closed->act, $closed->code]);
    }

    public function testDiscordSettingsAreHeldToWhatTheySay(): void
    {
        $settings = new Discord\Settings()
            ->gateway('wss://proxy.example/gateway')
            ->domains(['proxy.example'])
            ->helloWithin(5000)
            ->limits(new Limits()->bytes(16))
            ->backoff(new Backoff(250, 1000));
        $session = self::discord(settings: $settings);
        self::assertSame('wss://proxy.example/gateway?v=10&encoding=json', $session->url());
        $session->start(Millis::at(0));
        self::assertSame(5000, Millis::of($session->deadline()));
        $refused = Printing::thrown(static fn(): mixed => $session->received(Millis::at(10), self::HELLO));
        self::assertInstanceOf(GatewayError::class, $refused);
        self::assertSame(Reason::TooLarge, $refused->reason);
        [$lost] = $session->closed(Millis::at(20), null);
        self::assertSame([250, null], [$lost->wait, $lost->lost?->code]);
        $waits = self::discord(settings: new Discord\Settings()->callerWaits());
        $waits->start(Millis::at(0));
        self::assertSame(0, $waits->closed(Millis::at(10), null)[0]->wait);
    }

    public function testASessionIsTakenUpWhereAResumableSays(): void
    {
        $left = new Discord\Resumable(Secret::of('s-1'), 7, 'wss://gateway-us-east1-b.discord.gg');
        self::assertSame(['s-1', 7, 'wss://gateway-us-east1-b.discord.gg/'], [
            $left->sessionId()->expose(), $left->sequence, $left->url,
        ]);
        self::assertNull(new Discord\Resumable(Secret::of('s-1'), 7)->url);
        $session = Discord\Session::resumeFrom(
            Secret::of('discord-bot-token'),
            new Discord\Identify(0),
            new Discord\Settings(),
            $left,
        );
        self::assertSame([7, 's-1'], [$session->sequence(), $session->sessionId()?->expose()]);
        [$connect] = $session->start(Millis::at(0));
        self::assertSame('wss://gateway-us-east1-b.discord.gg/?v=10&encoding=json', $connect->url);
    }

    public function testASlackSessionTellsEachEffectAndWhatItDelivers(): void
    {
        $session = self::slack(new Slack\Settings()->agent('app/1.0')->api('https://proxy.example/api'));
        self::assertNull($session->deadline());
        $opening = $session->opening();
        self::assertSame('https://proxy.example/api/apps.connections.open', $opening->url()->expose());
        [$open] = $session->start();
        $request = $open->request();
        self::assertNotNull($request);
        self::assertSame(
            [Slack\Act::Open, null, null, null, null, null, null, null, null, null],
            [
                $open->act, $open->link, $open->code, $open->connections, $open->envelope, $open->lost, $open->wait,
                $open->error, $open->address(), $open->frame(),
            ],
        );
        self::assertSame(
            ['app/1.0', 'Bearer slack-app-token'],
            [$request->headers()->get('User-Agent')?->expose(), $request->headers()->get('Authorization')?->expose()],
        );
        [$connect] = $session->answered(Millis::at(100), self::addressed());
        self::assertSame([Slack\Act::Connect, 1, self::ADDRESS, null], [
            $connect->act, $connect->link, $connect->address()?->expose(), $connect->request(),
        ]);
        self::assertSame(10100, Millis::of($session->deadline()));
        [$hello] = $session->received(
            Millis::at(200),
            1,
            '{"type": "hello", "num_connections": 2, "debug_info": {"approximate_connection_time": 18060}}',
        );
        self::assertSame([Slack\Act::Hello, 2, null], [$hello->act, $hello->connections, $hello->link]);
        [$delivered] = $session->received(
            Millis::at(300),
            1,
            '{"envelope_id": "e-1", "type": "slash_commands", "payload": {"command": "/latest"},'
                . ' "accepts_response_payload": true, "retry_attempt": 1, "retry_reason": "timeout"}',
        );
        $envelope = $delivered->envelope;
        self::assertInstanceOf(Slack\Envelope::class, $envelope);
        self::assertSame(
            ['e-1', 'slash_commands', '{"command": "/latest"}', true, 1, 'timeout'],
            [
                $envelope->id, $envelope->kind, $envelope->payload(), $envelope->acceptsResponsePayload,
                $envelope->retryAttempt, $envelope->retryReason,
            ],
        );
        [$acknowledged] = $session->acknowledge('e-1', '{"text":"On it"}');
        self::assertSame(
            [Slack\Act::Send, 1, '{"envelope_id":"e-1","payload":{"text":"On it"}}'],
            [$acknowledged->act, $acknowledged->link, $acknowledged->frame()?->expose()],
        );
        self::assertSame('{"envelope_id":"e-1"}', $session->acknowledge('e-1')[0]->frame()?->expose());
        [$close] = $session->stop();
        self::assertSame([Slack\Act::Close, 1, Slack\Session::CLOSE], [$close->act, $close->link, $close->code]);
    }

    public function testASlackSessionSaysWhyItLostAConnectionAndWhyItStopped(): void
    {
        $session = self::slack(new Slack\Settings()->backoff(new Backoff(500, 4000))->helloWithin(3000));
        $session->start();
        $unanswered = HttpError::of(UnansweredKind::TimedOut, Slack\Session::API, 'scripted');
        [$lost] = $session->answered(Millis::at(100), $unanswered);
        $why = $lost->lost;
        self::assertNotNull($why);
        self::assertSame(
            [Slack\Act::Lost, null, 500, LostKind::Unanswered, null, 'timed_out'],
            [$lost->act, $lost->link, $lost->wait, $why->kind, $why->code, $why->unanswered?->kind()],
        );
        $session->tick(Millis::at(600));
        [$unaddressed] = $session->answered(
            Millis::at(700),
            new Response(200, Headers::received([]), '{"ok": false, "error": "internal_error"}'),
        );
        self::assertSame(
            [LostKind::Unaddressed, 200, 'internal_error', null],
            [
                $unaddressed->lost?->kind, $unaddressed->lost?->status, $unaddressed->lost?->said,
                $unaddressed->lost?->unanswered,
            ],
        );
        $session->tick(Millis::at(1700));
        [$connect] = $session->answered(Millis::at(1800), self::addressed());
        self::assertSame(4800, Millis::of($session->deadline()));
        [$closed] = $session->closed(Millis::at(1900), (int) $connect->link, 1011);
        self::assertSame([1, LostKind::Closed, 1011], [$closed->link, $closed->lost?->kind, $closed->lost?->code]);
        $session->tick(Millis::at(10000));
        [$stopped] = $session->answered(
            Millis::at(10100),
            new Response(200, Headers::received([]), '{"ok": false, "error": "invalid_auth"}'),
        );
        $error = $stopped->error;
        self::assertInstanceOf(GatewayError::class, $error);
        self::assertSame(
            [Slack\Act::Stop, Reason::Refused, 200, 'invalid_auth', null],
            [$stopped->act, $error->reason, $error->status, $error->said, $error->closeCode],
        );
    }

    public function testASlackSessionRenewsAsItIsTold(): void
    {
        $session = self::slack(new Slack\Settings()->renewBefore(2400000)->domains(['slack.com']));
        $session->start();
        $session->answered(Millis::at(0), self::addressed());
        $session->received(
            Millis::at(100),
            1,
            '{"type": "hello", "debug_info": {"approximate_connection_time": 3600}}',
        );
        // Asked for halfway through the hour, as the margin is longer than half of it.
        self::assertSame(1800100, Millis::of($session->deadline()));
    }

    /** A randomizer that draws nothing spreads no wait: the first beat falls a whole interval on. */
    public function testARandomizerWithNothingToGiveLeavesAWaitUnspread(): void
    {
        $session = self::discord(random: new Randomizer(new Draws([])));
        $session->start(Millis::at(0));
        $session->received(Millis::at(100), self::HELLO);
        self::assertSame(41350, Millis::of($session->deadline()));
        $own = self::discord(random: null);
        $own->start(Millis::at(0));
        $own->received(Millis::at(100), self::HELLO);
        self::assertLessThanOrEqual(41350, Millis::of($own->deadline()));
    }

    /** The end of a connection, told in a fiber that is let go of as the wait is drawn, is told again. */
    public function testASessionIsWholeWhereAFiberEndsInADraw(): void
    {
        $engine = new class implements Engine {
            public function generate(): string
            {
                if (Fiber::getCurrent() !== null) {
                    Fiber::suspend();
                }

                return str_repeat("\xff", 8);
            }
        };
        $slack = new Slack\Session(Secret::of('slack-app-token'), new Slack\Settings(), new Randomizer($engine));
        $slack->start();
        $slack->answered(Millis::at(100), self::addressed());
        $discord = self::discord(random: new Randomizer($engine));
        $discord->start(Millis::at(0));
        foreach ([
            static fn(): array => $slack->closed(Millis::at(200), 1),
            static fn(): array => $discord->closed(Millis::at(200)),
        ] as $closed) {
            $fiber = new Fiber($closed);
            $fiber->start();
            self::assertTrue($fiber->isSuspended());
            unset($fiber);

            self::assertCount(1, $closed());
        }
        self::assertNotNull($slack->deadline());
        self::assertNotNull($discord->deadline());
    }

    /** @return array<string, array{Closure(): mixed, Reason, string}> */
    public static function refused(): array
    {
        $ready = static function (): Discord\Session {
            $session = self::discord();
            $session->start(Millis::at(0));
            $session->received(Millis::at(10), self::HELLO);
            $session->received(Millis::at(20), self::READY);

            return $session;
        };

        return [
            'a gateway that is no wss address' => [
                static fn(): mixed => new Discord\Settings()->gateway('https://gateway.discord.gg'),
                Reason::BadUrl, 'bad_url',
            ],
            'a resumption at an address with a login' => [
                static fn(): mixed => new Discord\Resumable(Secret::of('s-1'), 1, 'wss://who@gateway.discord.gg'),
                Reason::BadUrl, 'bad_url',
            ],
            'a frame that is no JSON' => [
                static fn(): mixed => self::started()->received(Millis::at(10), '{"op": 10,'),
                Reason::Unreadable, 'unreadable',
            ],
            'what is sent before Discord took the session up' => [
                static fn(): mixed => self::discord()->send(Millis::at(0), 3, '{}'),
                Reason::NotReady, 'not_ready',
            ],
            'a heartbeat the caller sends' => [
                static fn(): mixed => $ready()->send(Millis::at(30), 1, 'null'),
                Reason::Reserved, 'reserved',
            ],
            'data that is no JSON' => [
                static fn(): mixed => $ready()->send(Millis::at(30), 3, '{'),
                Reason::BadPayload, 'bad_payload',
            ],
            'data longer than Discord takes' => [
                static fn(): mixed => $ready()->send(Millis::at(30), 3, '"' . str_repeat('x', 5000) . '"'),
                Reason::Oversized, 'oversized',
            ],
            'an empty agent' => [
                static fn(): mixed => new Slack\Settings()->agent(''),
                Reason::BadAgent, 'bad_agent',
            ],
            'an empty app-level token' => [
                static fn(): mixed => new Slack\Session(Secret::of(''), new Slack\Settings()),
                Reason::BadToken, 'bad_token',
            ],
            'an acknowledgement with no connection' => [
                static fn(): mixed => self::slack(new Slack\Settings())->acknowledge('e-1'),
                Reason::NotReady, 'not_ready',
            ],
            'an acknowledgement whose payload is no JSON' => [
                static fn(): mixed => self::connected()->acknowledge('e-1', '{'),
                Reason::BadPayload, 'bad_payload',
            ],
            'a Slack frame that is no JSON' => [
                static fn(): mixed => self::connected()->received(Millis::at(200), 1, 'hello'),
                Reason::Unreadable, 'unreadable',
            ],
        ];
    }

    #[DataProvider('refused')]
    public function testWhatIsRefusedSaysWhy(Closure $call, Reason $reason, string $kind): void
    {
        $refused = Printing::thrown($call);
        self::assertInstanceOf(GatewayError::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame([$reason, $reason, $kind], [$refused->reason, $refused->reason(), $refused->kind()]);
        $code = Code::declare('ACME-1', 503, 'Not connected', 'Connect again.', 'https://acme.example/errors');
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
    }

    public function testARefusalSaysWhereAFrameIsWrongAndHowLongTheRateLimitHolds(): void
    {
        $unread = Printing::thrown(
            static fn(): mixed => self::started()->received(Millis::at(10), '{"op": 1, "op": 2}'),
        );
        self::assertInstanceOf(GatewayError::class, $unread);
        self::assertSame([Reason::Repeated, 10], [$unread->reason, $unread->offset]);
        self::assertSame('the frame names a member twice, at byte 10', $unread->getMessage());
        // Every frame is sent at the one instant, so the first of them leaves the window a whole window on.
        $session = self::discord();
        $session->start(Millis::at(0));
        $session->received(Millis::at(10), self::HELLO);
        $session->received(Millis::at(10), self::READY);
        $limited = null;
        for ($sent = 0; $limited === null && $sent < Discord\Session::MOST_SENT; ++$sent) {
            try {
                $session->send(Millis::at(10), 3, '{}');
            } catch (GatewayError $refused) {
                $limited = $refused;
            }
        }
        self::assertInstanceOf(GatewayError::class, $limited);
        self::assertSame([Reason::Limited, Discord\Session::RATE_WINDOW], [$limited->reason, $limited->retryAfter]);
        // Half a second on, the wait is what is left of the window, a whole number of milliseconds.
        $later = Printing::thrown(static fn(): mixed => $session->send(Millis::at(510), 3, '{}'));
        self::assertInstanceOf(GatewayError::class, $later);
        self::assertSame(Discord\Session::RATE_WINDOW - 500, $later->retryAfter);
    }

    /** @return array<string, array{Closure(): mixed, class-string, string}> */
    public static function wrong(): array
    {
        $date = 'a DateTimeInterface was expected';

        return [
            'intents below zero' => [
                static fn(): mixed => new Discord\Identify(-1),
                ValueError::class,
                'the intents is a count from 0, not -1',
            ],
            'a shard past 32 bits' => [
                static fn(): mixed => new Discord\Identify(0)->shard(0, 4294967296),
                ValueError::class,
                'the shards is from 0 to 4294967295, not 4294967296',
            ],
            'a shard below zero' => [
                static fn(): mixed => new Discord\Identify(0)->shard(-1, 1),
                ValueError::class,
                'the shard is from 0 to 4294967295, not -1',
            ],
            'a domain that is no text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Slack\Settings()->domains([1]),
                TypeError::class,
                'a text of UTF-8 was expected',
            ],
            'a wait for a greeting below zero' => [
                static fn(): mixed => new Discord\Settings()->helloWithin(-1),
                ValueError::class,
                'the wait for a greeting is a count from 0, not -1',
            ],
            'a margin below zero' => [
                static fn(): mixed => new Slack\Settings()->renewBefore(-1),
                ValueError::class,
                'the margin before a connection ends is a count from 0, not -1',
            ],
            'a longest lifetime below zero' => [
                static fn(): mixed => new Slack\Settings()->lastsAtMost(-1),
                ValueError::class,
                'the longest a connection is held is a count from 0, not -1',
            ],
            'a limit below zero' => [
                static fn(): mixed => new Limits()->bytes(-1),
                ValueError::class,
                'a limit is a count from 0, not -1',
            ],
            'a sequence below zero' => [
                static fn(): mixed => new Discord\Resumable(Secret::of('s-1'), -1),
                ValueError::class,
                'the sequence is a count from 0, not -1',
            ],
            'a token that is not UTF-8' => [
                static fn(): mixed => self::discord(token: "\xff"),
                ValueError::class,
                'a secret in a text is UTF-8',
            ],
            'a randomizer that is none' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Slack\Session(Secret::of('xapp-1'), new Slack\Settings(), 'random'),
                TypeError::class,
                'a Random\Randomizer was expected',
            ],
            'a time that is no date' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => self::discord()->start('now'),
                TypeError::class,
                $date,
            ],
            'a time that is null' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => self::slack(new Slack\Settings())->tick(null),
                TypeError::class,
                $date,
            ],
            'a close code past 16 bits' => [
                static fn(): mixed => self::started()->closed(Millis::at(10), 65536),
                ValueError::class,
                'a close code is from 0 to 65535, not 65536',
            ],
            'an opcode past 8 bits' => [
                static fn(): mixed => self::discord()->send(Millis::at(0), 256, '{}'),
                ValueError::class,
                'an opcode is from 0 to 255, not 256',
            ],
            'a link below zero' => [
                static fn(): mixed => self::slack(new Slack\Settings())->closed(Millis::at(0), -1),
                ValueError::class,
                'a connection\'s link is a count from 0, not -1',
            ],
            'an answer that is neither a response nor an error' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => self::slack(new Slack\Settings())->answered(Millis::at(0), 'ok'),
                TypeError::class,
                'a Lunarlight\Http\Response or a Lunarlight\Http\HttpError was expected',
            ],
        ];
    }

    public function testADomainThatIsNoHostNameIsRefusedWhereItIsWrong(): void
    {
        $refused = Printing::thrown(
            static fn(): mixed => new Discord\Settings()->domains(['discord.gg', 'not a host']),
        );
        self::assertInstanceOf(HostNameError::class, $refused);
        self::assertSame(3, $refused->at);
    }

    #[DataProvider('wrong')]
    public function testWhatIsNoArgumentIsRefused(Closure $call, string $class, string $said): void
    {
        $refused = Printing::thrown($call);
        self::assertSame([$class, $said], [$refused::class, $refused->getMessage()]);
    }

    /**
     * The values of `constants` that `names` names, sorted by name, so that two sets compare
     * whatever order each was written or registered in.
     *
     * @param array<mixed> $constants
     * @param list<string> $names
     *
     * @return array<mixed>
     */
    private static function named(array $constants, array $names): array
    {
        $named = array_intersect_key($constants, array_flip($names));
        ksort($named, SORT_STRING);

        return $named;
    }

    /** A Discord session, made as each test says, otherwise of the bot's token and a randomizer of no draws. */
    private static function discord(
        ?Discord\Identify $identify = null,
        ?Discord\Settings $settings = null,
        ?Randomizer $random = new Randomizer(new Draws([])),
        string $token = 'discord-bot-token',
    ): Discord\Session {
        return new Discord\Session(
            Secret::of($token),
            $identify ?? new Discord\Identify(0),
            $settings ?? new Discord\Settings(),
            $random,
        );
    }

    /** A Discord session that started, waiting for Discord's greeting. */
    private static function started(): Discord\Session
    {
        $session = self::discord();
        $session->start(Millis::at(0));

        return $session;
    }

    /** A Slack session of `settings`, of the app's token and a randomizer of no draws. */
    private static function slack(Slack\Settings $settings): Slack\Session
    {
        return new Slack\Session(Secret::of('slack-app-token'), $settings, new Randomizer(new Draws([])));
    }

    /** A Slack session connected as the connection 1, not yet greeted. */
    private static function connected(): Slack\Session
    {
        $session = self::slack(new Slack\Settings());
        $session->start();
        $session->answered(Millis::at(100), self::addressed());

        return $session;
    }

    /** Slack's answer that names where a connection is to be had. */
    private static function addressed(): Response
    {
        $body = json_encode(['ok' => true, 'url' => self::ADDRESS], JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);

        return new Response(200, Headers::received([['Content-Type', 'application/json']]), $body);
    }
}
