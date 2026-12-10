<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use Closure;
use DateTimeImmutable;
use LogicException;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Gateway\Discord\Act;
use Lunarlight\Gateway\Discord\Dispatch;
use Lunarlight\Gateway\Discord\Effect;
use Lunarlight\Gateway\Discord\Identify;
use Lunarlight\Gateway\Discord\Resumable;
use Lunarlight\Gateway\Discord\Session;
use Lunarlight\Gateway\Discord\Settings;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Limits;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;
use ReflectionClassConstant;
use RuntimeException;
use ValueError;

final class DiscordTest extends TestCase
{
    public static function at(int $milliseconds): DateTimeImmutable
    {
        return Time::at($milliseconds);
    }

    /** The kind of the error `call` throws, or `none`. */
    public static function kindOf(Closure $call): string
    {
        try {
            $call();
        } catch (GatewayError $error) {
            return $error->kind();
        }

        return 'none';
    }

    /** A source of random bytes that has none to give. */
    public static function none(): Randomizer
    {
        return new Randomizer(new Script([]));
    }

    /** A source that gives `draw` every time. */
    public static function always(int $draw): Randomizer
    {
        return new Randomizer(new Script(array_fill(0, 1000, $draw)));
    }

    private static function identify(): Identify
    {
        return Identify::of(513)->properties('linux', 'bot', 'bot');
    }

    /** A session connected, greeted and taken up. */
    private static function held(?Randomizer $random = null, ?Settings $settings = null): Session
    {
        $session = new Session(Secret::of('bot.token-1'), self::identify(), $settings, $random ?? self::none());
        $session->start(self::at(0));
        $session->received(self::at(0), '{"op":10,"d":{"heartbeat_interval":41250}}');
        $session->received(
            self::at(10),
            '{"op":0,"s":1,"t":"READY","d":{"session_id":"session","resume_gateway_url":"wss://resume.discord.gg/"}}',
        );

        return $session;
    }

    /** @param list<Effect> $effects */
    private static function sent(array $effects): mixed
    {
        $frame = $effects[0]->frame ?? throw new RuntimeException('nothing sent');

        return json_decode($frame->expose(), true, flags: JSON_THROW_ON_ERROR);
    }

    public function testItNamesItselfAsTheCallerSaysInAShardWhereOneIsNamed(): void
    {
        $named = Identify::of(1);
        self::assertSame(1, $named->intents());
        self::assertNull($named->shard(1, 1));
        self::assertNull($named->shard(-1, 2));
        self::assertNull($named->shard(0, 2 ** 32));
        self::assertNotNull($named->shard(0, 2 ** 32 - 1));
        $session = new Session(Secret::of('t'), $named->shard(0, 2) ?? $named, null, self::none());
        $session->start(self::at(0));
        $greeted = $session->received(self::at(0), '{"op":10,"d":{}}');
        $system = ['Darwin' => 'macos', 'WINNT' => 'windows', 'SunOS' => 'solaris'][PHP_OS] ?? strtolower(PHP_OS);
        self::assertSame(
            ['Darwin' => 'macos', 'WINNT' => 'windows', 'SunOS' => 'solaris'],
            new ReflectionClassConstant(Identify::class, 'SYSTEMS')->getValue(),
        );
        self::assertSame(
            [
                'op' => 2,
                'd' => [
                    'token' => 't',
                    'intents' => 1,
                    'properties' => ['os' => $system, 'browser' => 'lunarlight', 'device' => 'lunarlight'],
                    'shard' => [0, 2],
                ],
            ],
            self::sent($greeted),
        );
        self::assertStringContainsString('"token":[REDACTED]', (string) $greeted[0]->frame);
        $this->expectExceptionObject(new ValueError('the intents are a count, not -1'));
        Identify::of(-1);
    }

    public function testItKeepsANamedTokenNamedWhereItRedactsIt(): void
    {
        $session = new Session(Secret::named('BOT', 'sekrit'), self::identify(), null, self::none());
        $session->start(self::at(0));
        $greeted = $session->received(self::at(0), '{"op":10}');
        self::assertStringContainsString('[REDACTED:BOT]', (string) $greeted[0]->frame);
        self::assertEquals(self::at(41_250), $session->deadline());
        self::assertSame(
            ['token' => '[REDACTED:BOT]', 'state' => 'open', 'sequence' => null, 'sessionId' => 'none'],
            $session->__debugInfo(),
        );
        self::assertStringNotContainsString('sekrit', print_r($session, true));
    }

    public function testItIsSetUpWithinWhatRustHolds(): void
    {
        $settings = new Settings();
        self::assertSame('bad_url', self::kindOf(static fn() => $settings->gateway('https://gateway.discord.gg')));
        $proxied = $settings->gateway('wss://proxy.example')->gateway('wss://other.example/?v=9');
        self::assertSame('wss://other.example/?v=9', new Session(Secret::of('t'), self::identify(), $proxied)->url());
        self::assertSame(
            'wss://proxy.example/?v=10&encoding=json',
            new Session(Secret::of('t'), self::identify(), $settings->gateway('wss://proxy.example'))->url(),
        );
        self::assertSame(Session::GATEWAY, new Session(Secret::of('t'), self::identify())->url());
        try {
            $settings->domains(['a..b']);
            self::fail('a domain that is no host name was taken');
        } catch (ValueError $error) {
            self::assertSame('"a..b" is not a host name', $error->getMessage());
        }
        $this->expectExceptionObject(
            new ValueError('the wait for a greeting is a count of milliseconds to 9007199254740991, not -1'),
        );
        $settings->helloWithin(-1);
    }

    public function testItRefusesACloseCodePastWhatOneIs(): void
    {
        $session = self::held();
        $this->expectExceptionObject(new ValueError('a close code is a number from 0 to 65535, not 70000'));
        $session->closed(self::at(20), 70_000);
    }

    public function testItRefusesACloseCodeBelowWhatOneIs(): void
    {
        $this->expectException(ValueError::class);
        self::held()->closed(self::at(20), -1);
    }

    public function testItRefusesAnOpcodePastWhatOneIs(): void
    {
        $session = self::held();
        $this->expectExceptionObject(new ValueError('an opcode is a number from 0 to 255, not 256'));
        $session->send(self::at(20), 256, '{}');
    }

    public function testItRefusesAnOpcodeBelowWhatOneIs(): void
    {
        $this->expectException(ValueError::class);
        self::held()->send(self::at(20), -1, '{}');
    }

    public function testItHandsOverWhatResumesItItsSessionIdRedacted(): void
    {
        $session = self::held();
        $resumable = $session->resumable() ?? throw new RuntimeException('nothing to resume');
        self::assertSame('session', $resumable->sessionId()->expose());
        self::assertSame('session', $session->sessionId()?->expose());
        self::assertSame(1, $session->sequence());
        self::assertSame('wss://resume.discord.gg/', $resumable->url());
        self::assertSame(
            'Resumable { id: [REDACTED], sequence: 1, url: Some("wss://resume.discord.gg/") }',
            (string) $resumable,
        );
        self::assertSame(
            '{"sessionId":"[REDACTED]","sequence":1,"url":"wss://resume.discord.gg/"}',
            json_encode($resumable, JSON_UNESCAPED_SLASHES),
        );
        self::assertStringNotContainsString('session"', print_r($resumable, true));
        self::assertStringNotContainsString("'session'", var_export($resumable->__debugInfo(), true));
        self::assertSame(
            'Resumable { id: [REDACTED], sequence: 3, url: Some("wss://resume.discord.gg/?x=\\\\y") }',
            (string) new Resumable(Secret::of('s'), 3, 'wss://resume.discord.gg/?x=\\y'),
        );
        $bare = new Resumable(Secret::of('s'), 2);
        self::assertSame(
            [
                null,
                '{"sessionId":"[REDACTED]","sequence":2,"url":null}',
                'Resumable { id: [REDACTED], sequence: 2, url: None }',
            ],
            [$bare->url(), json_encode($bare), (string) $bare],
        );
        self::assertSame(
            'bad_url',
            self::kindOf(static fn() => new Resumable(Secret::of('s'), 2, 'https://a.example')),
        );
        try {
            serialize($resumable);
            self::fail('a resumable session was serialised');
        } catch (LogicException $error) {
            self::assertStringContainsString('not serialised', $error->getMessage());
        }
        try {
            unserialize('O:' . \strlen(Resumable::class) . ':"' . Resumable::class . '":0:{}');
            self::fail('a resumable session was unserialised');
        } catch (LogicException $error) {
            self::assertStringContainsString('not unserialised', $error->getMessage());
        }
        $this->expectExceptionObject(new ValueError('the sequence is a count, not -2'));
        new Resumable(Secret::of('s'), -2);
    }

    public function testItTakesUpASessionAnotherLeftButNotAtAnAddressOutsideItsDomains(): void
    {
        $left = new Resumable(Secret::of('s'), 7, 'wss://evil.example/');
        $session = Session::resumeFrom(Secret::of('t'), self::identify(), new Settings(), self::none(), $left);
        self::assertEquals([Effect::connect(Session::GATEWAY)], $session->start(self::at(0)));
        self::assertSame([], $session->start(self::at(1)));
        self::assertSame(
            ['op' => 6, 'd' => ['token' => 't', 'session_id' => 's', 'seq' => 7]],
            self::sent($session->received(self::at(0), '{"op":10}')),
        );
        $inside = new Resumable(Secret::named('ID', 's'), 7, 'wss://resume.discord.gg/?v=6');
        $resumed = Session::resumeFrom(Secret::of('t'), self::identify(), new Settings(), self::none(), $inside);
        self::assertSame('wss://resume.discord.gg/?v=10&encoding=json', $resumed->url());
        $resumed->start(self::at(0));
        $frame = $resumed->received(self::at(0), '{"op":10}')[0]->frame;
        self::assertStringContainsString('"session_id":[REDACTED:ID]', (string) $frame);
    }

    public function testItShowsAnEventByItsLength(): void
    {
        $event = self::held()->received(self::at(20), '{"op":0,"t":"MESSAGE_CREATE","d":{"token":"é"}}');
        $dispatch = $event[0]->dispatch ?? throw new RuntimeException('no dispatch');
        self::assertSame(Act::Dispatch, $event[0]->act);
        self::assertSame(
            ['MESSAGE_CREATE', null, '{"token":"é"}'],
            [$dispatch->name(), $dispatch->sequence(), $dispatch->data()],
        );
        self::assertSame('Dispatch { name: "MESSAGE_CREATE", sequence: None, data: 14 bytes }', (string) $dispatch);
        self::assertSame('{"name":"MESSAGE_CREATE","sequence":null,"data":"14 bytes"}', json_encode($dispatch));
        self::assertSame(
            ['name' => 'MESSAGE_CREATE', 'sequence' => null, 'data' => '14 bytes'],
            $dispatch->__debugInfo(),
        );
        self::assertStringNotContainsString('token', Dumps::of($dispatch));
        $ready = self::held()->received(self::at(20), '{"op":0,"s":5,"t":"READY"}');
        self::assertSame('{"name":"READY","sequence":5,"data":"4 bytes"}', json_encode($ready[0]->dispatch));
        self::assertSame(
            'Dispatch { name: "R", sequence: Some(5), data: 4 bytes }',
            (string) new Dispatch('R', 5, 'null'),
        );
    }

    public function testItHandsOverANumberTooLargeForAFloatAsItWasWritten(): void
    {
        $large = '-99999999999999999999.5E899999999999';
        $event = self::held()->received(self::at(20), "{\"op\":0,\"s\":6,\"t\":\"\",\"d\":{$large}}");
        self::assertSame($large, ($event[0]->dispatch ?? throw new RuntimeException('no dispatch'))->data());
    }

    public function testItDoesNotFollowAResumeAddressThatIsNotAWssUrl(): void
    {
        $session = self::held();
        $session->received(
            self::at(20),
            '{"op":0,"t":"READY","d":{"session_id":"x","resume_gateway_url":"https://discord.gg"}}',
        );
        self::assertNull($session->resumable()?->url());
        $session->received(self::at(20), '{"op":0,"t":"READY","d":{"session_id":"x","resume_gateway_url":1}}');
        self::assertNull($session->resumable()?->url());
        $session->received(self::at(20), '{"op":0,"t":"READY","d":{"session_id":1}}');
        self::assertNull($session->resumable());
    }

    public function testItReadsWhatComesWhileGreetingAndAFrameWithoutItsOpcodeIsMalformed(): void
    {
        $session = new Session(Secret::of('t'), self::identify(), null, self::none());
        self::assertNull($session->deadline());
        self::assertSame([], $session->received(self::at(0), '{"op":11}'));
        self::assertSame([], $session->closed(self::at(0), 4004));
        self::assertSame([], $session->tick(self::at(0)));
        $session->start(self::at(0));
        self::assertSame([], $session->received(self::at(1), '{"op":11}'));
        self::assertSame([], $session->received(self::at(1), '{"op":99}'));
        self::assertSame('malformed', self::kindOf(static fn() => $session->received(self::at(1), '{"d":1}')));
        self::assertSame('malformed', self::kindOf(static fn() => $session->received(self::at(1), '{"op":null}')));
        self::assertSame('malformed', self::kindOf(static fn() => $session->received(self::at(1), '{"op":0}')));
        self::assertSame([], $session->tick(self::at(2)));
        self::assertSame('not_ready', self::kindOf(static fn() => $session->send(self::at(2), 3, '{}')));
        self::assertEquals([Effect::close(1000)], $session->received(self::at(3), '{"op":9,"d":true}'));
        // A refused session waits five seconds where there is no draw to spread it.
        self::assertEquals(self::at(5003), $session->deadline());
        self::assertSame([], $session->closed(self::at(4), 4004));
        self::assertSame([], $session->stop());
        self::assertSame([], $session->suspend());
        self::assertNull($session->deadline());
    }

    public function testAnInvalidSessionWaitsASpreadWhereThereIsADraw(): void
    {
        $session = new Session(Secret::of('t'), self::identify(), null, self::always(32_768));
        $session->start(self::at(0));
        $session->received(self::at(0), '{"op":10}');
        self::assertEquals([Effect::close(1000)], $session->received(self::at(10), '{"op":9,"d":false}'));
        self::assertEquals(self::at(3010), $session->deadline());
    }

    public function testItRefusesWhatTheCallerSendsThatIsNotJsonTooLongOrPastTheRateLimit(): void
    {
        $session = self::held(self::always(0));
        self::assertSame('bad_payload', self::kindOf(static fn() => $session->send(self::at(20), 3, '{')));
        self::assertSame(
            'oversized',
            self::kindOf(static fn() => $session->send(self::at(20), 3, '"' . str_repeat('x', 5000) . '"')),
        );
        self::assertSame(
            'oversized',
            self::kindOf(static fn() => $session->send(self::at(20), 3, '"' . str_repeat('x', 4090) . '"')),
        );
        self::assertSame('reserved', self::kindOf(static fn() => $session->send(self::at(20), 1, '{}')));
        self::assertSame('reserved', self::kindOf(static fn() => $session->send(self::at(20), 2, '{}')));
        self::assertSame('reserved', self::kindOf(static fn() => $session->send(self::at(20), 6, '{}')));
        self::assertSame('none', self::kindOf(static fn() => $session->send(self::at(20), 3, '[[[]]]')));
        $shallow = self::held(self::always(0), new Settings()->limits(new Limits()->bytes(1000)->depth(2)));
        self::assertSame('bad_payload', self::kindOf(static fn() => $shallow->send(self::at(20), 3, '[[[]]]')));
        $sent = 0;
        $refusal = null;
        while ($refusal === null) {
            try {
                $effects = $session->send(self::at(30), 3, ' {} ');
                self::assertSame('{"op":3,"d":{}}', $effects[0]->frame?->expose());
                ++$sent;
            } catch (GatewayError $error) {
                $refusal = $error;
            }
        }
        // Two frames went before, and a window of 41.25 seconds' beats holds back three more; one
        // more may go once the identification, sent at the start, leaves the window.
        self::assertSame(120 - 2 - 3, $sent);
        self::assertSame(['limited', 59_970], [$refusal->kind(), $refusal->wait]);
        self::assertSame('limited', self::kindOf(static fn() => $session->send(self::at(59_999), 3, '{}')));
        self::assertCount(1, $session->send(self::at(60_010), 3, '{}'));
        // A wait of part of a millisecond is rounded up, so a caller that waits as long is let through.
        try {
            $session->send(self::at(60_010)->modify('+500 usec'), 3, '{}');
            self::fail('the rate limit let one more through');
        } catch (GatewayError $error) {
            self::assertSame(10, $error->wait);
        }
    }

    public function testItKeepsNoMoreFramesThanTheWindowHolds(): void
    {
        $session = self::held();
        for ($beat = 0; $beat < 130; ++$beat) {
            $session->received(self::at(20), '{"op":1}');
        }
        self::assertSame('limited', self::kindOf(static fn() => $session->send(self::at(20), 3, '{}')));
    }

    public function testItEndsOnDiscordsSideWhenStoppedAndIsKeptThereWhenSuspended(): void
    {
        $stopped = self::held();
        self::assertEquals([Effect::close(1000)], $stopped->stop());
        self::assertNull($stopped->resumable());
        $suspended = self::held();
        self::assertEquals([Effect::close(4200)], $suspended->suspend());
        self::assertSame(1, $suspended->resumable()?->sequence());
        self::assertSame([], $suspended->received(self::at(30), '{"op":11}'));
    }

    public function testItStopsOnACloseCodeReconnectingCannotHelp(): void
    {
        $stop = self::held()->closed(self::at(20), 4014);
        self::assertSame(
            [Act::Stop, 'closed', 4014],
            [$stop[0]->act, $stop[0]->error?->kind(), $stop[0]->error?->closeCode],
        );
    }

    public function testItWaitsAsItsBackoffSays(): void
    {
        $settings = new Settings()->backoff(new Backoff(10, 20, false))->helloWithin(5);
        $session = self::held(self::none(), $settings);
        $session->closed(self::at(100));
        self::assertEquals(self::at(110), $session->deadline());
        $session->tick(self::at(110));
        self::assertEquals(self::at(115), $session->deadline());
        $session->tick(self::at(115));
        self::assertEquals(self::at(135), $session->deadline());
    }
}
