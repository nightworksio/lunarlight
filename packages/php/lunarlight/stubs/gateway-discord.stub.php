<?php

// The classes ext-lunarlight registers for `gateway` under `Lunarlight\Gateway\Discord\`: a session
// with Discord's Gateway, which does no I/O, what it is made with, and the effects it answers. Why a
// session refused or lost a connection is in `gateway.stub.php`. It is never loaded: the extension
// defines these classes. The extension's `tests/StubTest.php` holds each class, property and method
// here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Gateway\Discord {
    use DateTimeImmutable;
    use DateTimeInterface;
    use Lunarlight\Backoff\Backoff;
    use Lunarlight\Gateway\GatewayError;
    use Lunarlight\Gateway\Limits;
    use Lunarlight\Gateway\Lost;
    use Lunarlight\Http\HostNameError;
    use Lunarlight\Secret\Secret;
    use Lunarlight\Secret\SecretText;
    use Random\Randomizer;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * How the bot names itself to Discord when it identifies: the events it asks for, the operating
     * system, library and device it names, and its shard. Each setting answers a new one.
     */
    final class Identify
    {
        /** The intents it asks for. */
        public readonly int $intents;

        /**
         * The bot, asking for the events of `intents`, Discord's bit field, on the host's operating
         * system, as a library named `lunarlight`, in one shard.
         *
         * @throws ValueError where `intents` is below 0
         */
        public function __construct(int $intents)
        {
        }

        /**
         * The same, naming the operating system, the library and the device as the caller says:
         * Discord shows none of them to anyone, and reads them for its own statistics.
         */
        public function properties(string $os, string $browser, string $device): Identify
        {
        }

        /**
         * The same, as shard `id` of `count`, or null where `id` is not below `count`.
         *
         * @throws ValueError where either is below 0 or past 32 bits, which Discord holds them in
         */
        public function shard(int $id, int $count): ?Identify
        {
        }
    }

    /**
     * Where a session connects and resumes, how long it waits before it connects again, and how much
     * of a frame it reads. Each setting answers new settings.
     */
    final class Settings
    {
        /**
         * The gateway, resuming only under `discord.gg`, waiting as `Backoff`'s standard waits,
         * greeted within {@see Session::HELLO_WITHIN} and reading within the default `Limits`.
         */
        public function __construct()
        {
        }

        /**
         * The same, connecting first at `url`, as `GET /gateway/bot` answers it, with the gateway's
         * query where it names none. A session resumes with the same query.
         *
         * @throws GatewayError of `bad_url` where `url` is not a `wss` URL with a host and no login
         */
        public function gateway(string $url): Settings
        {
        }

        /**
         * The same, resuming under `domains` alone, each a host name, as where a proxy stands in front
         * of Discord.
         *
         * @param list<string> $domains
         *
         * @throws TypeError where one is no text
         * @throws HostNameError where one is no host name
         */
        public function domains(array $domains): Settings
        {
        }

        /** The same, waiting before it connects again as `backoff` says. */
        public function backoff(Backoff $backoff): Settings
        {
        }

        /**
         * The same, closing a connection Discord has not greeted within `milliseconds` of the session
         * asking for it, and connecting again after a wait.
         *
         * @throws ValueError where `milliseconds` is below 0
         */
        public function helloWithin(int $milliseconds): Settings
        {
        }

        /** The same, reading each frame within `limits`. */
        public function limits(Limits $limits): Settings
        {
        }

        /**
         * The same, leaving each wait before connecting again to the caller: the session connects at
         * the first `tick()` after a loss, which the caller calls once its own wait is over. The wait
         * Discord itself asks for is kept.
         */
        public function callerWaits(): Settings
        {
        }
    }

    /**
     * What a session needs to be taken up again, by this process or another: the session Discord
     * took up, the last sequence number it gave, and where it said to resume. The session id is a
     * credential of sorts: with the token, it takes over the session, so it is a `Secret`, and a
     * method.
     */
    final class Resumable
    {
        /** The last sequence number Discord gave. */
        public readonly int $sequence;

        /** Where Discord said to resume, or null for the gateway. */
        public readonly ?string $url;

        /**
         * The session `session_id`, whose last sequence number is `sequence`, to be resumed at `url`,
         * or at the gateway where it is null.
         *
         * @throws ValueError where `sequence` is below 0 or `session_id` is not UTF-8
         * @throws GatewayError of `bad_url` where `url` is not a `wss` URL with a host and no login
         */
        public function __construct(
            #[SensitiveParameter]
            Secret $session_id,
            int $sequence,
            ?string $url = null,
        ) {
        }

        /** The session Discord took up. */
        public function sessionId(): Secret
        {
        }
    }

    /** What the caller does next, by the name each has in every language. */
    enum Act: string
    {
        /** Open a WebSocket at `$url`, and hand what it receives to `received()` and its end to `closed()`. */
        case Connect = 'connect';

        /** Send the text frame `frame()`. */
        case Send = 'send';

        /** Close the WebSocket with `$code`. The session does not wait to be told it closed. */
        case Close = 'close';

        /** Discord dispatched `$dispatch`. */
        case Dispatch = 'dispatch';

        /**
         * The connection was lost, as `$lost` says, and the session connects again once `$wait` is
         * over: when `deadline()` names.
         */
        case Lost = 'lost';

        /** The session stopped, as `$error` says, and reconnecting cannot help. */
        case Stop = 'stop';
    }

    /**
     * An event Discord dispatched: its name, its sequence number and its data. `READY` and `RESUMED`
     * say the session was taken up. The data is the JSON Discord wrote, as it wrote it, and holds
     * whatever the event carries, an interaction's token among it, so it is a method and no printing
     * shows it.
     */
    final class Dispatch
    {
        /** The event's name, such as `MESSAGE_CREATE`. */
        public readonly string $name;

        /** Its sequence number, where Discord gave one. */
        public readonly ?int $sequence;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** Its data, the JSON Discord wrote. */
        public function data(): string
        {
        }
    }

    /**
     * What the caller does next, as a session tells it, by its `$act`: each property is null but for
     * the act it belongs to. A frame to send may carry the token, so it is a method, and a
     * `SecretText`.
     */
    final class Effect
    {
        /** What to do. */
        public readonly Act $act;

        /** Where to open a WebSocket. */
        public readonly ?string $url;

        /** The code to close the WebSocket with. */
        public readonly ?int $code;

        /** The event Discord dispatched. */
        public readonly ?Dispatch $dispatch;

        /** Why the connection was lost. */
        public readonly ?Lost $lost;

        /** How long the session waits before it connects again, in milliseconds. */
        public readonly ?int $wait;

        /** Why the session stopped. */
        public readonly ?GatewayError $error;

        /** Refuses to make one: only the extension does (see `never_made`). */
        public function __construct()
        {
        }

        /** The text frame to send, which an identification and a resumption carry the token in. */
        public function frame(): ?SecretText
        {
        }
    }

    /**
     * One session with Discord's Gateway, which does no I/O: it is told the time and each frame, and
     * answers the effects to carry out, in order. It identifies with the bot's token, beats at the
     * interval Discord's greeting names, reconnects and resumes where Discord allows it, and stops on
     * the close codes reconnecting cannot help. It holds the token and the randomizer its waits are
     * spread with, and shows neither.
     */
    final class Session
    {
        /** Where a session connects unless its settings say otherwise. */
        public const string GATEWAY = 'wss://gateway.discord.gg/?v=10&encoding=json';

        /** The domain a session resumes under unless its settings say otherwise. */
        public const string DOMAIN = 'discord.gg';

        /** How many frames a connection may send in `RATE_WINDOW`. */
        public const int MOST_SENT = 120;

        /** The window the rate limit counts in, in milliseconds. */
        public const int RATE_WINDOW = 60000;

        /** The most bytes of a frame Discord takes. */
        public const int MOST_PAYLOAD_BYTES = 4096;

        /** The close code that keeps the session on Discord's side, to be taken up again. */
        public const int RESUMING_CLOSE = 4200;

        /** The close code that ends the session on Discord's side too. */
        public const int ENDING_CLOSE = 1000;

        /** How long a session waits for Discord's greeting unless its settings say otherwise, in milliseconds. */
        public const int HELLO_WITHIN = 20000;

        /**
         * A session that identifies with `token` as `identify` says, under `settings`, its waits spread
         * by draws from `random`, or from PHP's own `random_bytes()` where it is null. A randomizer
         * that throws or gives nothing leaves a wait unspread, as the crate waits where its source
         * gives nothing.
         *
         * @throws ValueError where `token` is not UTF-8
         */
        public function __construct(
            #[SensitiveParameter]
            Secret $token,
            Identify $identify,
            Settings $settings,
            ?Randomizer $random = null,
        ) {
        }

        /**
         * A session that takes up the one `resumable` says, as the constructor makes one: its first
         * connection opens where Discord said to resume, where that is under the session's domains,
         * and resumes rather than identifying. Where Discord will not have it, it identifies afresh.
         *
         * @throws ValueError where `token` is not UTF-8
         */
        public static function resumeFrom(
            #[SensitiveParameter]
            Secret $token,
            Identify $identify,
            Settings $settings,
            Resumable $resumable,
            ?Randomizer $random = null,
        ): Session {
        }

        /**
         * Starts the session at `at`: connects to the gateway. A session that started already does
         * nothing more.
         *
         * @return list<Effect>
         */
        public function start(DateTimeInterface $at): array
        {
        }

        /**
         * Where the next connection opens: where Discord said to resume, while the session is taken up
         * again there, or the gateway.
         *
         * @phpstan-impure
         */
        public function url(): string
        {
        }

        /**
         * The last sequence number Discord gave, which a beat and a resumption carry.
         *
         * @phpstan-impure
         */
        public function sequence(): ?int
        {
        }

        /**
         * The session Discord took up, where it did.
         *
         * @phpstan-impure
         */
        public function sessionId(): ?Secret
        {
        }

        /**
         * What another session needs to take this one up, where Discord took it up and gave a sequence
         * number, and it was not ended on Discord's side.
         *
         * @phpstan-impure
         */
        public function resumable(): ?Resumable
        {
        }

        /**
         * How often the connection beats, in milliseconds, as Discord's greeting said: null before a
         * connection is greeted, and once it is lost.
         *
         * @phpstan-impure
         */
        public function beatEvery(): ?int
        {
        }

        /**
         * Whether Discord took the session up on the connection it holds: it dispatched `READY` or `RESUMED` there.
         *
         * @phpstan-impure
         */
        public function takenUp(): bool
        {
        }

        /**
         * When `tick()` is next to be called: when the next beat is due, when the session gives up on
         * a greeting, or when it connects again. Null before it starts and once it stopped.
         *
         * @phpstan-impure
         */
        public function deadline(): ?DateTimeImmutable
        {
        }

        /**
         * What to do with the text `frame` the connection received at `at`. A frame that comes while
         * no connection is open is the last connection's, and is not read.
         *
         * @return list<Effect>
         *
         * @throws GatewayError where the frame is not JSON, is larger or deeper than the session's
         *                      `Limits`, names a member twice, or is not written as Discord writes
         *                      one: the session is then as it was
         */
        public function received(DateTimeInterface $at, #[SensitiveParameter] string $frame): array
        {
        }

        /**
         * What to do now that the connection closed at `at` with `code`, or was lost or never opened
         * with none: stop where reconnecting cannot help, start afresh where the session cannot be
         * taken up again, and otherwise take it up again, each after a wait.
         *
         * @return list<Effect>
         *
         * @throws ValueError where `code` is outside 0 to 65535
         */
        public function closed(DateTimeInterface $at, ?int $code = null): array
        {
        }

        /**
         * What to do now that the time is `at`: beat where a beat is due, or reconnect where Discord
         * did not acknowledge the last one or did not greet the connection in time, and connect where
         * the wait before connecting is over.
         *
         * @return list<Effect>
         */
        public function tick(DateTimeInterface $at): array
        {
        }

        /**
         * Sends `data`, a JSON value, as the payload of opcode `op` at `at`, such as a presence update
         * (`3`). The session keeps room in each rate window for the beats it sends itself.
         *
         * @return list<Effect>
         *
         * @throws GatewayError `not_ready` before Discord took the session up on this connection,
         *                      `reserved` for what the session sends itself, `bad_payload` where
         *                      `data` is not JSON, `oversized` past `MOST_PAYLOAD_BYTES`, and
         *                      `limited`, with `$retryAfter`, where it would pass the rate limit
         * @throws ValueError where `op` is outside 0 to 255
         */
        public function send(DateTimeInterface $at, int $op, #[SensitiveParameter] string $data): array
        {
        }

        /**
         * Ends the session: closes the connection where one is open, with the code that ends the
         * session on Discord's side too.
         *
         * @return list<Effect>
         */
        public function stop(): array
        {
        }

        /**
         * Stops the session here and keeps it on Discord's side, for another to take up from what
         * `resumable()` answers.
         *
         * @return list<Effect>
         */
        public function suspend(): array
        {
        }
    }
}
