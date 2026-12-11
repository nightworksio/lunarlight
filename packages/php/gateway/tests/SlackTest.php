<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use Lunarlight\Gateway\Limits;
use Lunarlight\Gateway\Slack\Act;
use Lunarlight\Gateway\Slack\Effect;
use Lunarlight\Gateway\Slack\Session;
use Lunarlight\Gateway\Slack\Settings;
use Lunarlight\Http\Response;
use Lunarlight\Http\Unanswered;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use ValueError;

final class SlackTest extends TestCase
{
    /** A session with its first connection opened, whose draws are none. */
    private static function opened(?Settings $settings = null): Session
    {
        $session = new Session(Secret::of('xapp-1'), $settings, DiscordTest::none());
        $session->start();
        $session->answered(Time::at(0), new Response(200, [], '{"ok":true,"url":"wss://a.slack.com/link?ticket=t"}'));

        return $session;
    }

    /** A session with its first connection opened and greeted, that is to last ten minutes. */
    private static function greeted(): Session
    {
        $session = self::opened();
        $session->received(Time::at(10), 1, '{"type":"hello","debug_info":{"approximate_connection_time":600}}');

        return $session;
    }

    public function testItAsksForAConnectionWithItsTokenAsABearer(): void
    {
        $request = new Session(Secret::of('xapp-1'), new Settings()->api('https://proxy.example/api'))->opening();
        self::assertSame(
            ['POST', 'https://proxy.example/api/apps.connections.open', 65_536],
            [$request->method, $request->url->expose(), $request->mostBytes],
        );
        self::assertSame(
            [['Content-Type', 'application/x-www-form-urlencoded'], ['Authorization', 'Bearer [REDACTED]']],
            array_map(static fn(array $header): array => [$header[0], (string) $header[1]], $request->headers),
        );
        self::assertSame(
            'https://p.example/apps.connections.open',
            new Session(Secret::of('x'), new Settings()->api('https://p.example/'))->opening()->url->expose(),
        );
        self::assertSame(
            Session::API . '/apps.connections.open',
            new Session(Secret::of('x'))->opening()->url->expose(),
        );
    }

    public function testItIsSetUpWithinWhatRustHolds(): void
    {
        $settings = new Settings();
        try {
            $settings->renewBefore(-1);
            self::fail('a negative margin was taken');
        } catch (ValueError $error) {
            self::assertStringStartsWith('the margin before a connection ends is a count', $error->getMessage());
        }
        try {
            $settings->domains(['10.1']);
            self::fail('a number was taken as a domain');
        } catch (ValueError $error) {
            self::assertSame('"10.1" is not a host name', $error->getMessage());
        }
        $this->expectExceptionObject(
            new ValueError('the wait for a greeting is a count of milliseconds to 9007199254740991, not -2'),
        );
        $settings->helloWithin(-2);
    }

    public function testItKeepsTheTicketOfAnAddressASecret(): void
    {
        $session = new Session(Secret::of('xapp-1'), null, DiscordTest::none());
        self::assertEquals([Effect::open($session->opening())], $session->start());
        $effects = $session->answered(
            Time::at(0),
            new Response(200, [], '{"ok":true,"url":"wss://a.slack.com/link?ticket=t"}'),
        );
        self::assertSame(
            [Act::Connect, 1, 'wss://a.slack.com/link?[REDACTED]', 'wss://a.slack.com/link?ticket=t'],
            [$effects[0]->act, $effects[0]->link, (string) $effects[0]->address, $effects[0]->address?->expose()],
        );
        $plain = new Session(Secret::of('xapp-1'), null, DiscordTest::none());
        $plain->start();
        $bare = $plain->answered(Time::at(0), new Response(200, [], '{"ok":true,"url":"wss://a.slack.com/link"}'));
        self::assertSame('wss://a.slack.com/link', (string) $bare[0]->address);
        self::assertSame(
            ['token' => '[REDACTED]', 'state' => 'settled', 'live' => 1, 'fresh' => null],
            $plain->__debugInfo(),
        );
    }

    /** @return iterable<string, array{Response|Unanswered}> */
    public static function unread(): iterable
    {
        yield 'unconnected' => [Unanswered::Unconnected];
        yield 'broken' => [Unanswered::Broken];
        yield 'timed out' => [Unanswered::TimedOut];
        yield 'a failure' => [new Response(500, [], '')];
        yield 'below 200' => [new Response(199, [], '')];
        yield 'past 299' => [new Response(300, [], '')];
        yield 'too many, saying not how long' => [new Response(429, [], '')];
        yield 'longer than read' => [new Response(200, [], null)];
        yield 'not UTF-8' => [new Response(200, [], "\xff")];
        yield 'not JSON' => [new Response(200, [], '{')];
        yield 'no address' => [new Response(200, [], '{"ok":true}')];
        yield 'an address that is no text' => [new Response(200, [], '{"ok":true,"url":1}')];
        yield 'an address that is not wss' => [new Response(200, [], '{"ok":true,"url":"https://a.slack.com/"}')];
        yield 'ok that is no bool' => [new Response(200, [], '{"ok":1}')];
        yield 'a refusal in capitals' => [new Response(200, [], '{"ok":false,"error":"Invalid_Auth"}')];
        yield 'a refusal of another kind' => [new Response(200, [], '{"ok":false,"error":"fatal_error"}')];
        yield 'a refusal that is no text' => [new Response(200, [], '{"ok":false,"error":2}')];
        yield 'a refusal too long' => [new Response(200, [], '{"ok":false,"error":"' . str_repeat('a', 65) . '"}')];
        yield 'a refusal as long as one is' => [
            new Response(200, [], '{"ok":false,"error":"' . str_repeat('a', 64) . '"}'),
        ];
        yield 'rate limited, saying not how long' => [new Response(200, [], '{"ok":false,"error":"ratelimited"}')];
    }

    /** @return array{list<Effect>, ?int} */
    private static function again(Response|Unanswered $answer): array
    {
        $session = new Session(Secret::of('x'), null, DiscordTest::none());
        $session->start();
        $effects = $session->answered(Time::at(0), $answer);
        $deadline = $session->deadline();

        return [$effects, $deadline === null ? null : (int) $deadline->format('Uv')];
    }

    #[DataProvider('unread')]
    public function testItAsksAgainForAnAnswerItCannotRead(Response|Unanswered $answer): void
    {
        self::assertSame([[], 1000], self::again($answer));
    }

    public function testItStopsWhereSlackRefusesAndWaitsAsLongAsSlackSays(): void
    {
        [$effects] = self::again(new Response(403, [], ''));
        self::assertSame(
            [Act::Stop, 'refused', 403, null],
            [$effects[0]->act, $effects[0]->error?->kind(), $effects[0]->error?->status, $effects[0]->error?->said],
        );
        [$effects] = self::again(new Response(401, [], ''));
        self::assertSame(401, $effects[0]->error?->status);
        [$effects] = self::again(new Response(200, [], '{"ok":false,"error":"token_revoked"}'));
        self::assertSame(
            ['refused', 200, 'token_revoked'],
            [$effects[0]->error?->kind(), $effects[0]->error?->status, $effects[0]->error?->said],
        );
        [$effects] = self::again(Unanswered::Refused);
        self::assertSame('unreachable', $effects[0]->error?->kind());
        [$effects] = self::again(new Response(200, [], '{"ok":true,"url":"wss://slack.com.evil.example/"}'));
        self::assertSame('outside', $effects[0]->error?->kind());
        self::assertSame(
            5000,
            self::again(new Response(200, [['Retry-After', '5']], '{"ok":false,"error":"ratelimited"}'))[1],
        );
        self::assertSame(7000, self::again(new Response(429, [['Retry-After', '7']], ''))[1]);
        self::assertSame(1000, self::again(new Response(429, [['Retry-After', '0.5']], ''))[1]);
    }

    public function testItChangesNothingForWhatComesOverNoConnectionItHoldsOrWhenItAskedForNone(): void
    {
        $session = self::opened();
        self::assertSame([], $session->answered(Time::at(1), new Response(200, [], '')));
        self::assertSame([], $session->received(Time::at(1), 9, '{'));
        self::assertSame([], $session->received(Time::at(1), 1, '{"type":"events_api"}'));
        self::assertSame([], $session->received(Time::at(1), 1, '{"envelope_id":"e"}'));
        self::assertSame(
            'malformed',
            DiscordTest::kindOf(static fn() => $session->received(Time::at(1), 1, '{"type":1}')),
        );
        self::assertSame([], $session->closed(Time::at(1), 9));
        self::assertSame([], $session->start());
        self::assertEquals(Time::at(10_000), $session->deadline());
        self::assertNull(new Session(Secret::of('x'))->deadline());
    }

    public function testItShowsAnEnvelopeByItsLength(): void
    {
        $session = self::opened();
        $delivered = $session->received(
            Time::at(5),
            1,
            '{"type":"events_api","envelope_id":"e-1","payload":{"a":"é"},"retry_attempt":2,"retry_reason":"timeout","'
                . 'accepts_response_payload":true}',
        );
        $envelope = $delivered[0]->envelope ?? throw new RuntimeException('no envelope');
        self::assertSame(
            ['e-1', 'events_api', '{"a":"é"}', true, 2, 'timeout'],
            [
                $envelope->id(),
                $envelope->kind(),
                $envelope->payload(),
                $envelope->acceptsResponsePayload(),
                $envelope->retryAttempt(),
                $envelope->retryReason(),
            ],
        );
        self::assertSame(
            'Envelope { id: "e-1", kind: "events_api", payload: 10 bytes, accepts_response_payload: true, '
                . 'retry_attempt: 2, retry_reason: Some("timeout") }',
            (string) $envelope,
        );
        $shown = '{"id":"e-1","kind":"events_api","payload":"10 '
            . 'bytes","acceptsResponsePayload":true,"retryAttempt":2,"retryReason":"timeout"}';
        self::assertSame($shown, json_encode($envelope));
        self::assertSame($shown, json_encode($envelope->__debugInfo()));
        self::assertStringNotContainsString('"a"', Dumps::of($envelope));
        $plain = $session->received(Time::at(5), 1, '{"type":"x","envelope_id":"e-2","retry_reason":""}');
        self::assertSame(
            '{"id":"e-2","kind":"x","payload":"4 '
                . 'bytes","acceptsResponsePayload":false,"retryAttempt":0,"retryReason":null}',
            json_encode($plain[0]->envelope),
        );
        self::assertSame(
            'Envelope { id: "e-2", kind: "x", payload: 4 bytes, accepts_response_payload: false, retry_attempt: 0, '
                . 'retry_reason: None }',
            (string) $plain[0]->envelope,
        );
        self::assertSame(
            'malformed',
            DiscordTest::kindOf(
                static fn() => $session->received(
                    Time::at(5),
                    1,
                    '{"type":"x","envelope_id":"e","accepts_response_payload":1}',
                ),
            ),
        );
    }

    public function testItRefusesAnAcknowledgementThatCarriesWhatIsNotJson(): void
    {
        $session = self::opened();
        self::assertSame('bad_payload', DiscordTest::kindOf(static fn() => $session->acknowledge('e', '{')));
        self::assertSame(
            'bad_payload',
            DiscordTest::kindOf(static fn() => $session->acknowledge('e', '"' . str_repeat('x', 70_000) . '"')),
        );
        $shallow = self::opened(new Settings()->limits(new Limits()->bytes(100)->depth(1)));
        self::assertSame('bad_payload', DiscordTest::kindOf(static fn() => $shallow->acknowledge('e', '[[]]')));
        self::assertEquals(
            [Effect::send(1, SecretText::of('{"envelope_id":"e","payload":{"text":"hi"}}'))],
            $session->acknowledge('e', ' {"text":"hi"} '),
        );
        self::assertSame('{"envelope_id":"e\"1"}', $session->acknowledge('e"1')[0]->frame?->expose());
    }

    public function testItRenewsAConnectionOnlyWhereSlackSaysItLastsLongEnough(): void
    {
        $session = self::opened();
        $session->received(Time::at(10), 1, '{"type":"hello","debug_info":{"approximate_connection_time":599}}');
        self::assertNull($session->deadline());
        $session->received(Time::at(10), 1, '{"type":"hello","debug_info":{"approximate_connection_time":"600"}}');
        self::assertNull($session->deadline());
        $session->received(Time::at(10), 1, '{"type":"hello","debug_info":{"approximate_connection_time":600}}');
        self::assertEquals(Time::at(300_010), $session->deadline());
        $near = self::opened(new Settings()->renewBefore(60_000));
        self::assertEquals(
            [Effect::hello(3)],
            $near->received(
                Time::at(10),
                1,
                '{"type":"hello","num_connections":3,"debug_info":{"approximate_connection_time":3600}}',
            ),
        );
        self::assertEquals(Time::at(3_540_010), $near->deadline());
        $endless = self::opened();
        $endless->received(
            Time::at(10),
            1,
            '{"type":"hello","debug_info":{"approximate_connection_time":9223372036854775807}}',
        );
        self::assertSame('253402207200999', $endless->deadline()?->format('Uv'));
    }

    public function testItSwitchesOverOnceSlackGreetsTheNextConnection(): void
    {
        $session = self::greeted();
        self::assertEquals([Effect::open($session->opening())], $session->tick(Time::at(300_010)));
        self::assertSame([], $session->tick(Time::at(300_011)));
        $session->answered(Time::at(300_020), new Response(200, [], '{"ok":true,"url":"wss://b.slack.com/"}'));
        self::assertEquals(Time::at(310_020), $session->deadline());
        $envelope = $session->received(Time::at(300_030), 1, '{"type":"x","envelope_id":"old"}');
        self::assertSame('old', $envelope[0]->envelope?->id());
        self::assertEquals(
            [Effect::close(1, 1000), Effect::hello(null)],
            $session->received(Time::at(300_040), 2, '{"type":"hello"}'),
        );
        // The envelope the old connection carried is acknowledged over the new one.
        self::assertSame(2, $session->acknowledge('old')[0]->link);
        self::assertNull($session->deadline());
        self::assertEquals(
            [Effect::close(2, 1000)],
            $session->received(Time::at(300_050), 2, '{"type":"disconnect","reason":"refresh_requested"}'),
        );
        self::assertEquals(Time::at(301_050), $session->deadline());
    }

    public function testTheHeldConnectionServesOnWhereTheNextOneIsNotGreetedInTime(): void
    {
        $session = self::greeted();
        $session->tick(Time::at(300_010));
        $session->answered(Time::at(300_020), new Response(200, [], '{"ok":true,"url":"wss://b.slack.com/"}'));
        self::assertEquals([Effect::close(2, 1000)], $session->tick(Time::at(310_020)));
        self::assertEquals(Time::at(311_020), $session->deadline());
        self::assertSame(1, $session->acknowledge('e')[0]->link);
        self::assertEquals([Effect::open($session->opening())], $session->tick(Time::at(311_020)));
        $session->answered(Time::at(311_030), new Response(200, [], '{"ok":true,"url":"wss://c.slack.com/"}'));
        self::assertSame([], $session->closed(Time::at(311_040), 1));
        self::assertSame(3, $session->acknowledge('e')[0]->link);
        self::assertEquals([Effect::close(3, 1000)], $session->tick(Time::at(321_030)));
        self::assertEquals(Time::at(323_030), $session->deadline());
        self::assertSame('not_ready', DiscordTest::kindOf(static fn() => $session->acknowledge('e')));
    }

    public function testTheNextConnectionThatEndsIsAskedForAgain(): void
    {
        $session = self::greeted();
        $session->tick(Time::at(300_010));
        $session->answered(Time::at(300_020), new Response(200, [], '{"ok":true,"url":"wss://b.slack.com/"}'));
        self::assertSame([], $session->closed(Time::at(300_030), 2));
        self::assertEquals(Time::at(301_030), $session->deadline());
    }

    public function testItStopsWhereSocketModeIsTurnedOff(): void
    {
        $session = self::greeted();
        $effects = $session->received(Time::at(20), 1, '{"type":"disconnect","reason":"link_disabled"}');
        self::assertEquals(Effect::close(1, 1000), $effects[0]);
        self::assertSame([Act::Stop, 'disabled'], [$effects[1]->act, $effects[1]->error?->kind()]);
    }

    public function testItClosesBothConnectionsWhenItStopsAndStaysStopped(): void
    {
        $session = self::greeted();
        $session->tick(Time::at(300_010));
        $session->answered(Time::at(300_020), new Response(200, [], '{"ok":true,"url":"wss://b.slack.com/"}'));
        self::assertEquals([Effect::close(1, 1000), Effect::close(2, 1000)], $session->stop());
        self::assertSame([], $session->tick(Time::at(400_000)));
        self::assertNull($session->deadline());
        self::assertSame('not_ready', DiscordTest::kindOf(static fn() => $session->acknowledge('e')));
    }
}
