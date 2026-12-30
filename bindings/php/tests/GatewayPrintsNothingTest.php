<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Gateway;
use Lunarlight\Gateway\Discord;
use Lunarlight\Gateway\Slack;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Response;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Draws;
use Lunarlight\Tests\Support\Millis;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;
use ReflectionClass;
use ReflectionMethod;

/**
 * Nothing a class of `Lunarlight\Gateway\` holds can be printed (AGENTS.md rule 3), as each other
 * component's test holds its own: each made, printed every way PHP prints an object and refused by
 * `serialize`. What no printing may show is a token, a frame that carries one, a session's id, the
 * ticket in Slack's address, a dispatch's data and an envelope's payload. The credentials here are
 * made up, and spelled in two halves so that no scanner reads them as real ones.
 */
final class GatewayPrintsNothingTest extends TestCase
{
    /** The bot's and the app's token. */
    private const string TOKEN = 'xoxb-' . 'n0t-a-real-token';

    /** A session Discord took up, which with the token takes it over. */
    private const string SESSION = 'session-' . 'n0t-a-real-one';

    /** The ticket in the address Slack names, which opens a connection as the app. */
    private const string TICKET = 'ticket-' . 'n0t-a-real-one';

    /** What a dispatch and an envelope carry, which may be an interaction's token. */
    private const string CARRIED = 'carried-' . 'n0t-a-real-one';

    /** The classes only the extension makes. */
    private const array MADE_BY_IT = [
        Gateway\Lost::class, Discord\Dispatch::class, Discord\Effect::class, Slack\Envelope::class,
        Slack\Effect::class,
    ];

    /**
     * Every class of gateway the extension registers, as each other component's `made()` lists its
     * own.
     *
     * @return array<class-string, non-empty-list<(Closure(): object)|string|null>>
     */
    public static function made(): array
    {
        $held = [self::TOKEN, self::SESSION, self::TICKET, self::CARRIED];

        return [
            Gateway\GatewayError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => self::discord()->received(Millis::at(10), '{"t": "' . self::CARRIED),
                ),
                ...$held,
            ],
            Gateway\Limits::class => [static fn(): object => new Gateway\Limits()->bytes(64), ...$held],
            Gateway\Lost::class => [
                static fn(): object => self::unanswered()->lost ?? throw new Error('a loss says why'),
                ...$held,
            ],
            Discord\Identify::class => [
                static fn(): object => new Discord\Identify(1)->shard(0, 2) ?? throw new Error('the shard is one'),
                ...$held,
            ],
            Discord\Settings::class => [static fn(): object => new Discord\Settings()->callerWaits(), ...$held],
            Discord\Resumable::class => [
                static fn(): object => new Discord\Resumable(Secret::of(self::SESSION), 2),
                ...$held,
            ],
            Discord\Dispatch::class => [
                static fn(): object => self::dispatched()->dispatch ?? throw new Error('a dispatch holds its event'),
                ...$held,
            ],
            Discord\Effect::class => [static fn(): object => self::identified(), ...$held],
            Discord\Session::class => [static fn(): object => self::discord(), ...$held],
            Slack\Settings::class => [static fn(): object => new Slack\Settings()->agent('app/1.0'), ...$held],
            Slack\Envelope::class => [
                static fn(): object => self::delivered()->envelope ?? throw new Error('a delivery holds its envelope'),
                ...$held,
            ],
            Slack\Effect::class => [static fn(): object => self::connecting(), ...$held],
            Slack\Session::class => [static fn(): object => self::slack(), ...$held],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** Each effect that carries a credential prints none, whichever act it is. */
    public function testNoEffectPrintsWhatItCarries(): void
    {
        foreach ([self::dispatched(), self::delivered(), self::slack()->start()[0]] as $effect) {
            foreach (Printing::printed($effect) as $printer => $printed) {
                foreach ([self::TOKEN, self::CARRIED] as $held) {
                    self::assertStringNotContainsString($held, $printed, $printer);
                }
            }
        }
    }

    public function testOnlyTheExtensionMakesWhatItHandsOut(): void
    {
        foreach (self::MADE_BY_IT as $class) {
            $made = self::made()[$class][0];
            self::assertInstanceOf(Closure::class, $made);
            $constructor = new ReflectionMethod($class, '__construct');
            self::assertTrue($constructor->isPrivate(), $class);
            $refused = Printing::thrown(static fn(): mixed => $constructor->invoke($made()));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }

    /** A session written into a text by mistake fails there. */
    public function testASessionHasNoString(): void
    {
        foreach ([Discord\Session::class, Slack\Session::class, Discord\Effect::class, Slack\Effect::class] as $class) {
            self::assertFalse(new ReflectionClass($class)->hasMethod('__toString'), $class);
        }
    }

    /** A Discord session of the token, started. */
    private static function discord(): Discord\Session
    {
        $session = new Discord\Session(
            Secret::of(self::TOKEN),
            new Discord\Identify(0),
            new Discord\Settings(),
            new Randomizer(new Draws([])),
        );
        $session->start(Millis::at(0));

        return $session;
    }

    /** The identification, which carries the token. */
    private static function identified(): Discord\Effect
    {
        return self::discord()->received(Millis::at(10), '{"op": 10, "d": {"heartbeat_interval": 41250}}')[0];
    }

    /** An event whose data carries what may be an interaction's token. */
    private static function dispatched(): Discord\Effect
    {
        $session = self::discord();
        $session->received(Millis::at(10), '{"op": 10, "d": {"heartbeat_interval": 41250}}');

        return $session->received(
            Millis::at(20),
            '{"op": 0, "s": 1, "t": "READY", "d": {"session_id": "' . self::SESSION . '", "token": "'
                . self::CARRIED . '"}}',
        )[0];
    }

    /** A Slack session of the token. */
    private static function slack(): Slack\Session
    {
        return new Slack\Session(Secret::of(self::TOKEN), new Slack\Settings(), new Randomizer(new Draws([])));
    }

    /**
     * The loss of a request for a connection nothing answered. The session asks first, as an
     * answer that comes while no request is out changes nothing.
     */
    private static function unanswered(): Slack\Effect
    {
        $session = self::slack();
        $session->start();

        return $session->answered(
            Millis::at(100),
            HttpError::of(UnansweredKind::TimedOut, Slack\Session::API, 'it took too long'),
        )[0];
    }

    /** The connection Slack named, whose address carries a ticket. */
    private static function connecting(): Slack\Effect
    {
        $session = self::slack();
        $session->start();
        $body = '{"ok": true, "url": "wss://wss-primary.slack.com/link/?ticket=' . self::TICKET . '"}';

        return $session->answered(Millis::at(100), new Response(200, Headers::received([]), $body))[0];
    }

    /** A delivery whose payload carries what may be a response URL. */
    private static function delivered(): Slack\Effect
    {
        $session = self::slack();
        $session->start();
        $body = '{"ok": true, "url": "wss://wss-primary.slack.com/link/?ticket=' . self::TICKET . '"}';
        $session->answered(Millis::at(100), new Response(200, Headers::received([]), $body));

        return $session->received(
            Millis::at(200),
            1,
            '{"envelope_id": "e-1", "type": "events_api", "payload": {"response_url": "' . self::CARRIED . '"}}',
        )[0];
    }
}
