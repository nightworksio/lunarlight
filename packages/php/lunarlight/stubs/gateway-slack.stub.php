<?php

// The classes ext-lunarlight registers for `gateway` under `Lunarlight\Gateway\Slack\`: a Socket
// Mode session of a Slack app, which does no I/O, what it is made with, and the effects it answers.
// Why a session refused or lost a connection is in `gateway.stub.php`. It is never loaded: the
// extension defines these classes. The extension's `tests/StubTest.php` holds each class, property
// and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Gateway\Slack {
    use DateTimeImmutable;
    use DateTimeInterface;
    use Lunarlight\Backoff\Backoff;
    use Lunarlight\Gateway\GatewayError;
    use Lunarlight\Gateway\Limits;
    use Lunarlight\Gateway\Lost;
    use Lunarlight\Http\HostNameError;
    use Lunarlight\Http\HttpError;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use Random\Randomizer;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * Where a session asks for a connection and connects, how long it waits before it asks again,
     * and how much of a frame it reads. Each setting answers new settings.
     */
    final class Settings
    {
        /**
         * Slack's Web API, connecting only under `slack.com`, waiting as `Backoff`'s standard waits,
         * greeted within {@see Session::HELLO_WITHIN}, renewing {@see Session::RENEW_BEFORE} before a
         * connection ends and reading within the default `Limits`.
         */
        public function __construct()
        {
        }

        /** The same, asking for a connection of the Web API at `api`, as where a proxy or a test server stands in. */
        public function api(string $api): Settings
        {
        }

        /**
         * The same, the request for a connection saying it is sent by `agent` in its `User-Agent`, as
         * an app names itself in each request it sends Slack's Web API.
         *
         * @throws GatewayError of `bad_agent` where `agent` is empty, or holds a byte the header would
         *                      not carry as it is written
         */
        public function agent(string $agent): Settings
        {
        }

        /**
         * The same, connecting under `domains` alone, each a host name.
         *
         * @param list<string> $domains
         *
         * @throws TypeError where one is no text
         * @throws HostNameError where one is no host name
         */
        public function domains(array $domains): Settings
        {
        }

        /** The same, waiting before it asks again as `backoff` says. */
        public function backoff(Backoff $backoff): Settings
        {
        }

        /**
         * The same, closing a connection Slack has not greeted within `milliseconds` of the session
         * connecting, and asking for another after a wait.
         *
         * @throws ValueError where `milliseconds` is below 0
         */
        public function helloWithin(int $milliseconds): Settings
        {
        }

        /**
         * The same, asking for the connection that is to take over `milliseconds` before the one
         * held ends, and never sooner than halfway through its lifetime.
         *
         * @throws ValueError where `milliseconds` is below 0
         */
        public function renewBefore(int $milliseconds): Settings
        {
        }

        /**
         * The same, holding a connection for `milliseconds` at most, however much longer Slack said it
         * lasts, and for that long where Slack did not say: the next is asked for as before an end
         * Slack named. Less than ten minutes is those ten.
         *
         * @throws ValueError where `milliseconds` is below 0
         */
        public function lastsAtMost(int $milliseconds): Settings
        {
        }

        /** The same, reading each frame within `limits`. */
        public function limits(Limits $limits): Settings
        {
        }
    }

    /** What the caller does next, by the name each has in every language. */
    enum Act: string
    {
        /** Send the request `request()`, and hand what it came to to `answered()`. */
        case Open = 'open';

        /** Open a WebSocket at `address()`, as the connection `$link`. */
        case Connect = 'connect';

        /** Send the text frame `frame()` over the connection `$link`. */
        case Send = 'send';

        /** Close the connection `$link` with `$code`. The session does not wait to be told it closed. */
        case Close = 'close';

        /** Slack greeted a connection, ready to deliver, saying it holds `$connections` where it said. */
        case Hello = 'hello';

        /** Slack delivered `$envelope`, which the caller acknowledges. */
        case Envelope = 'envelope';

        /**
         * The connection `$link` was lost, or the one asked for was not had where it is null, as
         * `$lost` says, and the session asks again once `$wait` is over: when `deadline()` names.
         */
        case Lost = 'lost';

        /** The session stopped, as `$error` says, and asking again cannot help. */
        case Stop = 'stop';
    }

    /**
     * One delivery Slack made, which the caller acknowledges by its id within three seconds, or Slack
     * delivers it again. The payload is the JSON Slack wrote, as it wrote it, and holds whatever the
     * delivery carries, a `response_url` that answers as the app among it, so it is a method and no
     * printing shows it.
     */
    final class Envelope
    {
        /** The id the acknowledgement names. */
        public readonly string $id;

        /** What it delivers, such as `events_api`, `slash_commands` or `interactive`. */
        public readonly string $kind;

        /** Whether the acknowledgement may carry a payload, as an answer to a slash command or an interaction. */
        public readonly bool $acceptsResponsePayload;

        /** How many times Slack delivered it before, unacknowledged. */
        public readonly int $retryAttempt;

        /** Why Slack delivered it again, where it did. */
        public readonly ?string $retryReason;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** What it carries, the JSON Slack wrote. */
        public function payload(): string
        {
        }
    }

    /**
     * What the caller does next, as a session tells it, by its `$act`: each property is null but for
     * the acts it belongs to. The request carries the app-level token, an address its ticket and a
     * frame what it acknowledges, so each is a method.
     */
    final class Effect
    {
        /** What to do. */
        public readonly Act $act;

        /** The connection to connect, send over or close, or that was lost. */
        public readonly ?int $link;

        /** The code to close the connection with. */
        public readonly ?int $code;

        /** How many connections the app holds, this one among them, where Slack said as it greeted one. */
        public readonly ?int $connections;

        /** The envelope Slack delivered. */
        public readonly ?Envelope $envelope;

        /** Why the connection was lost, or was not had. */
        public readonly ?Lost $lost;

        /** How long the session waits before it asks again, in milliseconds. */
        public readonly ?int $wait;

        /** Why the session stopped. */
        public readonly ?GatewayError $error;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** The request that asks Slack for a connection, with the app-level token as its bearer. */
        public function request(): ?Request
        {
        }

        /** Where to open a WebSocket, its query holding a ticket. */
        public function address(): ?SecretText
        {
        }

        /** The text frame to send. */
        public function frame(): ?SecretText
        {
        }
    }

    /**
     * One Socket Mode session of a Slack app, which does no I/O: it is told the time, what its
     * requests came to and each frame, and answers the effects to carry out, in order. It asks
     * `apps.connections.open` for an address, connects there, hands over each envelope for the
     * caller to acknowledge, opens the next connection before Slack ends the one it holds, and stops
     * where Slack refuses the token or Socket Mode is turned off. Each connection is a number, its
     * link. It holds the app-level token and the randomizer its waits are spread with, and shows
     * neither.
     */
    final class Session
    {
        /** Where a session asks for a connection unless its settings say otherwise. */
        public const string API = 'https://slack.com/api';

        /** The domain a session connects under unless its settings say otherwise. */
        public const string DOMAIN = 'slack.com';

        /** The most bytes of Slack's answer to the request for a connection that are read. */
        public const int MOST_ANSWER_BYTES = 65536;

        /** The code a session closes a connection with. */
        public const int CLOSE = 1000;

        /** How long a session waits for Slack's greeting unless its settings say otherwise, in milliseconds. */
        public const int HELLO_WITHIN = 10000;

        /**
         * How long before a connection ends a session asks for the next unless its settings say
         * otherwise, in milliseconds.
         */
        public const int RENEW_BEFORE = 300000;

        /**
         * How long a session holds a connection at most unless its settings say otherwise, in
         * milliseconds: where Slack did not say how long it lasts, or said longer.
         */
        public const int LONGEST_LIFETIME = 3600000;

        /**
         * A session of the app whose app-level token is `token`, under `settings`, its waits spread by
         * draws from `random`, or from PHP's own `random_bytes()` where it is null. A randomizer that
         * throws or gives nothing leaves a wait unspread, as the crate waits where its source gives
         * nothing.
         *
         * @throws GatewayError of `bad_token` where `token` is empty, or holds a byte its header would
         *                      not carry as it is
         * @throws ValueError where `token` is not UTF-8
         */
        public function __construct(
            #[SensitiveParameter]
            Secret $token,
            Settings $settings,
            ?Randomizer $random = null,
        ) {
        }

        /**
         * Starts the session: asks for a connection. A session that started already does nothing
         * more.
         *
         * @return list<Effect>
         */
        public function start(): array
        {
        }

        /**
         * The request that asks Slack for a connection: a `POST` to `apps.connections.open`, with the
         * app-level token as its bearer. It holds the token, so it is a method.
         */
        public function opening(): Request
        {
        }

        /**
         * When `tick()` is next to be called: the soonest of when the wait before asking again is
         * over, when the session gives up on a greeting, and when it asks for the connection that is
         * to take over. Null where none of them is to come.
         *
         * @phpstan-impure
         */
        public function deadline(): ?DateTimeImmutable
        {
        }

        /**
         * What to do with what the request for a connection came to at `at`, a `Response`, or the
         * `HttpError` of a request nothing answered: connect where Slack answered with an address,
         * stop where it refused the token or the address is outside the session's domains, and ask
         * again after a wait otherwise. An answer that comes while no request is out changes nothing.
         *
         * @return list<Effect>
         */
        public function answered(DateTimeInterface $at, Response|HttpError $answer): array
        {
        }

        /**
         * What to do with the text `frame` the connection `link` received at `at`. A frame that comes
         * over a connection the session no longer holds is that connection's last, and is not read.
         *
         * @return list<Effect>
         *
         * @throws GatewayError where the frame is not JSON, is larger or deeper than the session's
         *                      `Limits`, names a member twice, or is not written as Slack writes one:
         *                      the session is then as it was
         * @throws ValueError where `link` is below 0
         */
        public function received(DateTimeInterface $at, int $link, #[SensitiveParameter] string $frame): array
        {
        }

        /**
         * The frame that acknowledges the envelope `id`, carrying `payload`, a JSON value, where the
         * envelope accepts one. It goes over the newest connection Slack greeted, whichever the
         * envelope came by.
         *
         * @return list<Effect>
         *
         * @throws GatewayError `not_ready` where no connection is open, and `bad_payload` where
         *                      `payload` is not JSON
         */
        public function acknowledge(string $id, #[SensitiveParameter] ?string $payload = null): array
        {
        }

        /**
         * What to do now that the connection `link` closed at `at` with `code`, or was lost or never
         * opened with none: go on over the one that was to take over from it, or ask for another
         * after a wait.
         *
         * @return list<Effect>
         *
         * @throws ValueError where `link` is below 0 or `code` outside 0 to 65535
         */
        public function closed(DateTimeInterface $at, int $link, ?int $code = null): array
        {
        }

        /**
         * What to do now that the time is `at`: close a connection Slack did not greet in time, ask for
         * the connection that is to take over from one Slack is about to end, and ask for a connection
         * where the wait before asking again is over.
         *
         * @return list<Effect>
         */
        public function tick(DateTimeInterface $at): array
        {
        }

        /**
         * Ends the session: closes every connection it holds.
         *
         * @return list<Effect>
         */
        public function stop(): array
        {
        }
    }
}
