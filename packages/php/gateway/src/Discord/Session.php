<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Discord;

use DateTimeImmutable;
use DateTimeInterface;
use LogicException;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Backoff\Draw;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Internal\Address;
use Lunarlight\Gateway\Internal\Drawn;
use Lunarlight\Gateway\Internal\Frame;
use Lunarlight\Gateway\Internal\Time;
use Lunarlight\Gateway\Kind;
use Lunarlight\Http\Url;
use Lunarlight\Json\Json;
use Lunarlight\Json\Node;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Random\Randomizer;
use SensitiveParameter;
use ValueError;

/**
 * One session with Discord's Gateway: it identifies as the bot, beats as often as Discord asks,
 * resumes where it can, and hands over each event Discord dispatches.
 *
 * It does no I/O. The caller opens the WebSocket at the address a {@see Act::Connect} effect names,
 * hands over each text frame with `received` and the end of the connection with `closed`, and
 * calls `tick` once the time `deadline` names has come. Each answers with the effects to carry out,
 * in their order.
 *
 * A process that restarts takes the session up where the last one left it: it keeps what
 * `resumable()` answers, ends the last with `suspend()` where it can, and starts the next with
 * {@see Session::resumeFrom}, which resumes rather than identifying afresh, so no identification is
 * spent and no event is missed.
 *
 * It holds the token as a {@see Secret}, so nothing that prints it shows the token, and the source
 * of random bytes its waits are spread with.
 */
final class Session
{
    /**
     * Where a session connects where it was told nowhere else: version 10 of the Gateway, in JSON,
     * uncompressed. A bot that asks Discord's `GET /gateway/bot` first connects where that answers.
     */
    public const string GATEWAY = 'wss://gateway.discord.gg/?v=10&encoding=json';

    /** The domain the Gateway is under, the only one where a session resumes unless it is told others. */
    public const string DOMAIN = 'discord.gg';

    /** The most frames a connection may send in {@see Session::RATE_WINDOW}, Discord's rate limit. */
    public const int MOST_SENT = 120;

    /** The window {@see Session::MOST_SENT} is counted over, in milliseconds. */
    public const int RATE_WINDOW = 60_000;

    /** The most bytes of one frame a session sends. Discord closes a connection that sends a longer one. */
    public const int MOST_PAYLOAD_BYTES = 4096;

    /**
     * The close code a session closes with where it means to resume: any code but `1000` and
     * `1001` keeps the session on Discord's side, and this one is no code Discord sends itself.
     */
    public const int RESUMING_CLOSE = 4200;

    /** The close code a session closes with where it ends the session on Discord's side. */
    public const int ENDING_CLOSE = 1000;

    /**
     * How long a session waits for Discord's greeting on a connection it opened, in milliseconds,
     * unless it is told otherwise.
     *
     * Discord greets a connection with its first frame, as soon as it is open, so one that has said
     * nothing for this long is held by something that is not Discord's Gateway, such as a proxy that
     * took the socket and forwards nothing. The bound covers the opening of the socket too. Twenty
     * seconds is short against what waiting costs: a session that resumes is handed every event it
     * missed, so a late greeting loses nothing, while one that gives up early on a gateway that is
     * merely slow waits out a backoff for nothing.
     */
    public const int HELLO_WITHIN = 20_000;

    /** An event Discord dispatches. */
    private const int DISPATCH = 0;
    /** A beat, sent by either side. */
    private const int HEARTBEAT = 1;
    /** The bot naming itself. */
    private const int IDENTIFY = 2;
    /** A session taken up again. */
    private const int RESUME = 6;
    /** Discord asking the session to reconnect. */
    private const int RECONNECT = 7;
    /** Discord refusing the session. */
    private const int INVALID_SESSION = 9;
    /** Discord greeting the connection with how often to beat. */
    private const int HELLO = 10;
    /** Discord acknowledging a beat. */
    private const int HEARTBEAT_ACK = 11;

    /** How often to beat where Discord's greeting names no interval it can be, in milliseconds. */
    private const int BEAT = 41_250;
    /**
     * The shortest interval a session beats at, whatever Discord's greeting names: a greeting that
     * asks for a beat each millisecond would otherwise have the session spend its rate limit on
     * beats alone.
     */
    private const int SHORTEST_BEAT = 1000;
    /** The shortest wait before identifying afresh after Discord refused a session; it asks for one to five seconds. */
    private const int AFRESH_FROM = 1000;
    /** How far the wait before identifying afresh is spread past the shortest. */
    private const int AFRESH_SPREAD = 4000;
    /**
     * The close codes after which reconnecting cannot help: the token was refused, the shard or the
     * API version is wrong, or the intents are not allowed.
     */
    private const array FATAL = [4004, 4010, 4011, 4012, 4013, 4014];
    /** The close codes after which the session cannot be taken up again: a wrong sequence, or a timeout. */
    private const array UNRESUMABLE = [4007, 4009];

    private const string IDLE = 'idle';
    private const string WAITING = 'waiting';
    private const string GREETING = 'greeting';
    private const string OPEN = 'open';
    private const string STOPPED = 'stopped';

    private readonly Settings $settings;

    /** Where the session is: idle, waiting to connect, waiting for a greeting, open, or stopped. */
    private string $state = self::IDLE;

    /** Until when it waits, to connect or for a greeting, in microseconds. */
    private int $until = 0;

    /** How often the open connection beats, in milliseconds. */
    private int $every = 0;

    /** When its next beat is due, in microseconds. */
    private int $next = 0;

    /** Whether Discord acknowledged its last beat. */
    private bool $acknowledged = true;

    /** Whether Discord took the session up on it. */
    private bool $ready = false;

    private ?int $sequence = null;

    private ?Secret $id = null;

    private ?Url $resume = null;

    private bool $resuming = false;

    private int $failures = 0;

    /**
     * When each frame of the open connection was sent, in microseconds, within the last window.
     *
     * @var list<int>
     */
    private array $sent = [];

    /**
     * A session for the bot whose token is `token`, identifying as `identify` says, spreading its
     * waits with draws from `random`, the host's own source where none is given.
     */
    public function __construct(
        #[SensitiveParameter]
        private readonly Secret $token,
        private readonly Identify $identify,
        ?Settings $settings = null,
        private readonly ?Randomizer $random = null,
    ) {
        $this->settings = $settings ?? new Settings();
    }

    /**
     * A session that takes up `resumable`, as another process left it: its first connection opens
     * where Discord said to resume, where that is under the session's domains, and resumes rather
     * than identifying. Where Discord will not have it, it identifies afresh, as any session does
     * whose resumption Discord refuses.
     */
    public static function resumeFrom(
        #[SensitiveParameter]
        Secret $token,
        Identify $identify,
        Settings $settings,
        ?Randomizer $random,
        #[SensitiveParameter]
        Resumable $resumable,
    ): self {
        $session = new self($token, $identify, $settings, $random);
        $url = $resumable->address();
        $session->resume = $url !== null && Address::under($url, $settings->domains) ? $url : null;
        $session->sequence = $resumable->sequence();
        $session->id = $resumable->sessionId();
        $session->resuming = true;

        return $session;
    }

    /**
     * Starts the session at `now`: connects to the gateway. A session that started already does
     * nothing more.
     *
     * @return list<Effect>
     */
    public function start(DateTimeInterface $now): array
    {
        $at = Time::micros($now);

        return $this->state === self::IDLE ? $this->connect($at) : [];
    }

    /**
     * Where the next connection opens: where Discord said to resume, while the session is taken up
     * again there, or the gateway.
     */
    public function url(): string
    {
        return $this->resume !== null && $this->resuming
            ? $this->resume->withQuery($this->settings->query)->href()
            : $this->settings->gateway->href();
    }

    /** The last sequence number Discord gave, which a beat and a resumption carry. */
    public function sequence(): ?int
    {
        return $this->sequence;
    }

    /** The session Discord took up, where it did. */
    public function sessionId(): ?Secret
    {
        return $this->id;
    }

    /**
     * What another session needs to take this one up, where Discord took it up and gave a sequence
     * number, and it was not ended on Discord's side.
     */
    public function resumable(): ?Resumable
    {
        return $this->id === null || $this->sequence === null
            ? null
            : new Resumable($this->id, $this->sequence, $this->resume?->href());
    }

    /**
     * When `tick` is next to be called: when the next beat is due, when the session gives up on a
     * greeting, or when it connects again. Nothing before it starts and once it stopped.
     */
    public function deadline(): ?DateTimeImmutable
    {
        return Time::instant(match ($this->state) {
            self::WAITING, self::GREETING => $this->until,
            self::OPEN => $this->next,
            default => null,
        });
    }

    /**
     * What to do with the text `frame` the connection received at `now`. A frame that comes while
     * no connection is open is the last connection's, and is not read.
     *
     * @return list<Effect>
     *
     * @throws GatewayError where the frame is not JSON, is larger or deeper than the session's
     *                      limits, names a member twice, or is not written as Discord writes one.
     *                      The session is then as it was.
     */
    public function received(DateTimeInterface $now, #[SensitiveParameter] string $frame): array
    {
        $at = Time::micros($now);
        if (!$this->connected()) {
            return [];
        }
        $root = Frame::read($frame, $this->settings->limits);
        $op = Frame::count(Frame::member($root, 'op'))
            ?? throw new GatewayError(Kind::Malformed, offset: 0);
        $sequence = Frame::optional($root, 's', Frame::count(...));
        $name = Frame::optional($root, 't', Frame::text(...));
        $data = Frame::member($root, 'd');
        if ($op === self::DISPATCH && $name === null) {
            throw new GatewayError(Kind::Malformed, offset: 0);
        }
        if ($sequence !== null) {
            $this->sequence = $sequence;
        }
        switch ($op) {
            case self::HELLO:
                return $this->hello($at, $data);
            case self::HEARTBEAT:
                return [$this->beat($at)];
            case self::HEARTBEAT_ACK:
                if ($this->state === self::OPEN) {
                    $this->acknowledged = true;
                }

                return [];
            case self::RECONNECT:
                return $this->reconnect($at, true, self::RESUMING_CLOSE);
            case self::INVALID_SESSION:
                if (Frame::bool($data) === true && $this->id !== null) {
                    return $this->reconnect($at, true, self::RESUMING_CLOSE);
                }
                $drawn = Drawn::of($this->random);
                $afresh = self::AFRESH_FROM
                    + ($drawn === null ? self::AFRESH_SPREAD : Draw::share(self::AFRESH_SPREAD, $drawn));

                return $this->reconnect($at, false, self::ENDING_CLOSE, $afresh);
            case self::DISPATCH:
                return $this->dispatched($frame, $name ?? '', $sequence, $data);
            default:
                return [];
        }
    }

    /**
     * What to do now that the connection closed with `code`, or was lost or never opened with
     * none: stop where reconnecting cannot help, start the session afresh where it cannot be taken
     * up again, and otherwise take it up again, each after a wait. The end of a connection the
     * session closed itself, or of one while none is open, changes nothing.
     *
     * @return list<Effect>
     *
     * @throws ValueError where `code` is not from 0 to 65,535
     */
    public function closed(DateTimeInterface $now, ?int $code = null): array
    {
        $at = Time::micros($now);
        if ($code !== null && ($code < 0 || $code > 0xFFFF)) {
            throw new ValueError("a close code is a number from 0 to 65535, not {$code}");
        }
        if (!$this->connected()) {
            return [];
        }
        if ($code !== null && \in_array($code, self::FATAL, true)) {
            $this->state = self::STOPPED;

            return [Effect::stop(new GatewayError(Kind::Closed, closeCode: $code))];
        }

        return $this->reconnect($at, $code === null || !\in_array($code, self::UNRESUMABLE, true), null);
    }

    /**
     * What to do now that the time is `now`: beat where a beat is due, or reconnect where Discord
     * did not acknowledge the last one or did not greet the connection in time, and connect where
     * the wait before connecting is over.
     *
     * @return list<Effect>
     */
    public function tick(DateTimeInterface $now): array
    {
        $at = Time::micros($now);
        if ($this->state === self::WAITING && $this->until <= $at) {
            return $this->connect($at);
        }
        if ($this->state === self::GREETING && $this->until <= $at) {
            return $this->reconnect($at, true, self::RESUMING_CLOSE);
        }
        if ($this->state === self::OPEN && $this->next <= $at) {
            if (!$this->acknowledged) {
                return $this->reconnect($at, true, self::RESUMING_CLOSE);
            }
            $this->next = Time::later($at, $this->every * 1000);
            $this->acknowledged = false;

            return [$this->beat($at)];
        }

        return [];
    }

    /**
     * Sends `data`, a JSON value, as the payload of opcode `op`, such as a presence update (`3`) or
     * a request for a guild's members (`8`).
     *
     * A connection may send {@see Session::MOST_SENT} frames in {@see Session::RATE_WINDOW}, and the
     * session holds back room in each window for the beats it sends itself, so a caller that sends
     * as fast as it can never costs the connection a beat.
     *
     * @return list<Effect>
     *
     * @throws GatewayError {@see Kind::NotReady} before Discord took the session up on this
     *                      connection; {@see Kind::Reserved} for a heartbeat, an identification or a
     *                      resumption, which the session sends itself; {@see Kind::BadPayload} where
     *                      `data` is not JSON; {@see Kind::Oversized} where the frame would be longer
     *                      than {@see Session::MOST_PAYLOAD_BYTES}; and {@see Kind::Limited}, with how
     *                      long until one more may go, where it would pass the rate limit
     * @throws ValueError where `op` is not from 0 to 255
     */
    public function send(DateTimeInterface $now, int $op, #[SensitiveParameter] string $data): array
    {
        $at = Time::micros($now);
        if ($op < 0 || $op > 0xFF) {
            throw new ValueError("an opcode is a number from 0 to 255, not {$op}");
        }
        if ($this->state !== self::OPEN || !$this->ready) {
            throw new GatewayError(Kind::NotReady);
        }
        if (\in_array($op, [self::HEARTBEAT, self::IDENTIFY, self::RESUME], true)) {
            throw new GatewayError(Kind::Reserved);
        }
        try {
            Frame::parse($data, self::MOST_PAYLOAD_BYTES, $this->settings->limits->mostDepth());
        } catch (GatewayError $error) {
            throw $error->kind === Kind::TooLarge
                ? new GatewayError(Kind::Oversized)
                : new GatewayError(Kind::BadPayload, offset: $error->offset);
        }
        $written = "{\"op\":{$op},\"d\":" . Frame::trimmed($data) . '}';
        if (\strlen($written) > self::MOST_PAYLOAD_BYTES) {
            throw new GatewayError(Kind::Oversized);
        }
        $reserved = min(intdiv(self::RATE_WINDOW, $this->every) + 2, self::MOST_SENT);
        $this->forgetSent($at);
        if (\count($this->sent) + $reserved >= self::MOST_SENT) {
            // Of the frames that must leave the window for one more to go, the last to leave it:
            // the beats a session sends itself can fill the window past the room a caller has.
            $opened = $this->sent[\count($this->sent) + $reserved - self::MOST_SENT];
            $wait = abs(Time::later($opened, self::RATE_WINDOW * 1000) - $at);

            throw new GatewayError(Kind::Limited, wait: intdiv($wait + 999, 1000));
        }

        return [$this->sending($at, SecretText::of($written))];
    }

    /**
     * Ends the session: closes the connection where one is open, with the code that ends the
     * session on Discord's side too, so it is not resumable any more.
     *
     * @return list<Effect>
     */
    public function stop(): array
    {
        $open = $this->connected();
        $this->state = self::STOPPED;
        $this->forget();

        return $open ? [Effect::close(self::ENDING_CLOSE)] : [];
    }

    /**
     * Stops the session here and keeps it on Discord's side, for another to take up from what
     * `resumable()` answers: closes the connection where one is open, with the code that keeps the
     * session, and does nothing more.
     *
     * @return list<Effect>
     */
    public function suspend(): array
    {
        $open = $this->connected();
        $this->state = self::STOPPED;

        return $open ? [Effect::close(self::RESUMING_CLOSE)] : [];
    }

    /** @return array{token: string, state: string, sequence: ?int, sessionId: string} */
    public function __debugInfo(): array
    {
        return [
            'token' => $this->token->redacted(),
            'state' => $this->state,
            'sequence' => $this->sequence,
            'sessionId' => $this->id?->redacted() ?? 'none',
        ];
    }

    /**
     * Its token would be written with it, so there is no serialised session: what resumes one is a {@see Resumable}.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new LogicException('a session is not serialised: keep what resumes it, a Resumable');
    }

    /**
     * Nor is one made from a serialised text, which could hold anything at all.
     *
     * @param array<mixed> $data
     */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a session is not unserialised: make it with new Session');
    }

    /** Whether a connection is open, greeted or not. */
    private function connected(): bool
    {
        return $this->state === self::GREETING || $this->state === self::OPEN;
    }

    /** Forgets the session Discord took up. */
    private function forget(): void
    {
        $this->id = null;
        $this->sequence = null;
        $this->resume = null;
    }

    /**
     * Opens a connection where the session is to, at `at`, to be greeted within the bound its
     * settings name.
     *
     * @return list<Effect>
     */
    private function connect(int $at): array
    {
        $this->state = self::GREETING;
        $this->until = Time::later($at, $this->settings->hello);
        $this->sent = [];

        return [Effect::connect($this->url())];
    }

    /**
     * Discord's greeting, which names how often to beat: the first beat at a share of the
     * interval, so bots that connected together do not all beat together, and the session named
     * or taken up again.
     *
     * @return list<Effect>
     */
    private function hello(int $at, ?Node $data): array
    {
        $named = Frame::count(Frame::member($data, 'heartbeat_interval'));
        $every = max($named === null || $named === 0 ? self::BEAT : min($named, Backoff::MOST), self::SHORTEST_BEAT);
        $drawn = Drawn::of($this->random);
        $first = $drawn === null ? $every : Draw::share($every, $drawn);
        $this->state = self::OPEN;
        $this->every = $every;
        $this->next = Time::later($at, $first * 1000);
        $this->acknowledged = true;
        $this->ready = false;

        return [$this->sending($at, $this->introduced())];
    }

    /**
     * The frame that names the session: a resumption, where the session is taken up again and
     * Discord gave it what that needs, or else an identification, which starts a session afresh.
     */
    private function introduced(): SecretText
    {
        $resuming = $this->resuming;
        $this->resuming = false;
        if ($resuming && $this->id !== null && $this->sequence !== null) {
            return SecretText::of('{"op":' . self::RESUME . ',"d":{"token":')
                ->thenSecret(self::quotedSecret($this->token))
                ->then(',"session_id":')
                ->thenSecret(self::quotedSecret($this->id))
                ->then(",\"seq\":{$this->sequence}}}");
        }
        $this->forget();

        return SecretText::of('{"op":' . self::IDENTIFY . ',"d":{"token":')
            ->thenSecret(self::quotedSecret($this->token))
            ->then($this->identify->written());
    }

    /**
     * An event Discord dispatched, read where it takes the session up.
     *
     * @return list<Effect>
     */
    private function dispatched(#[SensitiveParameter] string $frame, string $name, ?int $sequence, ?Node $data): array
    {
        if ($name === 'READY' || $name === 'RESUMED') {
            if ($name === 'READY') {
                $id = Frame::text(Frame::member($data, 'session_id'));
                $this->id = $id === null ? null : Secret::of($id);
                $resume = Frame::text(Frame::member($data, 'resume_gateway_url'));
                $this->resume = $resume === null ? null : $this->followed($resume);
            }
            if ($this->state === self::OPEN) {
                $this->ready = true;
            }
            $this->failures = 0;
        }

        return [Effect::dispatch(new Dispatch($name, $sequence, Frame::raw($frame, $data)))];
    }

    /** The address `text` names, where it is a `wss` URL under the session's domains. */
    private function followed(#[SensitiveParameter] string $text): ?Url
    {
        $url = Address::read($text);

        return $url !== null && Address::under($url, $this->settings->domains) ? $url : null;
    }

    /** The beat, carrying the last sequence number Discord gave. */
    private function beat(int $at): Effect
    {
        return $this->sending(
            $at,
            SecretText::of('{"op":' . self::HEARTBEAT . ',"d":' . ($this->sequence ?? 'null') . '}'),
        );
    }

    /**
     * Sends `frame`, counting it against the rate limit. No more frames are kept than a window
     * holds: a limit is read from the last of them, after those that left the window are forgotten.
     */
    private function sending(int $at, SecretText $frame): Effect
    {
        // @infection-ignore-all equivalent: the limit reads no further back than a window holds, so
        // any longer list reads alike; this bounds what is kept
        if (\count($this->sent) >= self::MOST_SENT) {
            array_shift($this->sent);
        }
        $this->sent[] = $at;

        return Effect::send($frame);
    }

    /** Forgets the frames sent longer ago than the rate limit's window. */
    private function forgetSent(int $at): void
    {
        while ($this->sent !== [] && Time::later($this->sent[0], self::RATE_WINDOW * 1000) <= $at) {
            array_shift($this->sent);
        }
    }

    /**
     * Closes the connection with `close` where it is the session's to close, and connects again
     * after a wait, of at least `floor` milliseconds where one is given: taking the session up
     * again where `resume` and Discord gave it one, and afresh otherwise.
     *
     * @return list<Effect>
     */
    private function reconnect(int $at, bool $resume, ?int $close, ?int $floor = null): array
    {
        $this->resuming = $resume && $this->id !== null;
        if (!$this->resuming) {
            $this->forget();
        }
        $wait = $this->settings->backoff->wait($this->failures, Drawn::of($this->random));
        if ($floor !== null) {
            $wait = max($wait, $floor);
        }
        $this->failures = min($this->failures + 1, Backoff::MOST_FAILURES);
        $this->state = self::WAITING;
        $this->until = Time::later($at, $wait * 1000);

        return $close === null ? [] : [Effect::close($close)];
    }

    /** `secret` written as a JSON string, kept a secret of the same name. */
    private static function quotedSecret(#[SensitiveParameter] Secret $secret): Secret
    {
        $quoted = Json::quoted($secret->expose());

        return $secret->name === null ? Secret::of($quoted) : Secret::named($secret->name, $quoted);
    }
}
