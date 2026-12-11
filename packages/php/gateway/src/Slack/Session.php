<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Slack;

use DateTimeImmutable;
use DateTimeInterface;
use LogicException;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Internal\Address;
use Lunarlight\Gateway\Internal\Answer;
use Lunarlight\Gateway\Internal\Drawn;
use Lunarlight\Gateway\Internal\Frame;
use Lunarlight\Gateway\Internal\Time;
use Lunarlight\Gateway\Kind;
use Lunarlight\Gateway\Limits;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Unanswered;
use Lunarlight\Json\Json;
use Lunarlight\Json\Node;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Random\Randomizer;
use SensitiveParameter;

/**
 * One Socket Mode session of a Slack app: a connection asked for with the app-level token, each
 * envelope handed over to be acknowledged, the next connection asked for before Slack ends the one
 * held, and a new one whenever Slack ends one anyway.
 *
 * It does no I/O. The caller sends the request an {@see Act::Open} effect carries through any
 * client and hands the answer to `answered`, opens a WebSocket as each {@see Act::Connect} effect
 * says, keeping it by its link, hands over each text frame with `received` and the end of each
 * connection with `closed`, each naming the connection, acknowledges each envelope with
 * `acknowledge`, and calls `tick` once the time `deadline` names has come.
 *
 * Slack ends each connection after a while, and says in its greeting about how long, as
 * `debug_info.approximate_connection_time`, in seconds. A session asks for the next connection a
 * margin before then, {@see Session::RENEW_BEFORE} unless it is told otherwise, and holds both while
 * the new one opens: Slack delivers over either, and every envelope is handed over whichever it came
 * by. Once Slack greets the new connection, the session closes the old one and acknowledges over the
 * new one, so nothing waits on a connection Slack is about to end. Where the new one cannot be had,
 * the old one serves on, and the session asks again after a wait.
 *
 * It holds the app-level token as a {@see Secret}, and the source of random bytes its waits are
 * spread with.
 */
final class Session
{
    /**
     * Where Slack's Web API is, with no `/` at its end, which the request for a connection goes to
     * where the session is told nowhere else.
     */
    public const string API = 'https://slack.com/api';

    /** The domain Socket Mode's addresses are under, the only one a session connects to unless it is told others. */
    public const string DOMAIN = 'slack.com';

    /**
     * The most bytes of the answer to the request for a connection that are read: a small object
     * with one address in it.
     */
    public const int MOST_ANSWER_BYTES = 64 * 1024;

    /** The close code a session closes with: Slack keeps nothing of a connection once it is gone. */
    public const int CLOSE = 1000;

    /**
     * How long a session waits for Slack's greeting on a connection it opened, in milliseconds,
     * unless it is told otherwise.
     *
     * Slack greets a connection with its first frame, as soon as it is open, and delivers nothing
     * over it before then, so one that has said nothing for this long is held by something that is
     * not Slack, such as a proxy that took the socket and forwards nothing. Ten seconds, because
     * what Slack could not deliver meanwhile is not kept for long: it tries an event again a few
     * times over some minutes, and then drops it.
     */
    public const int HELLO_WITHIN = 10_000;

    /**
     * How long before Slack ends a connection a session asks for the one that is to take over from
     * it, in milliseconds, unless it is told otherwise.
     *
     * Slack says about how long a connection lasts, and no more precisely than that, so the margin
     * is wide: five minutes against a lifetime of hours costs one connection opened that much early,
     * while one opened too late leaves the app with none until it is.
     */
    public const int RENEW_BEFORE = 300_000;

    /** The method of Slack's Web API that answers with an address to connect to. */
    private const string OPEN = 'apps.connections.open';

    /**
     * The shortest lifetime of a connection that a session renews before it ends, in microseconds.
     * Slack limits how often a connection may be asked for, and a session that renewed one of a few
     * seconds would ask that often; one that is to last less than this is left for Slack to end.
     */
    private const int SHORTEST_LIFETIME = 600_000_000;

    /** The reason a disconnect gives where Socket Mode was turned off for the app. */
    private const string LINK_DISABLED = 'link_disabled';

    /**
     * The error codes with which Slack refuses the token itself, or what it is allowed to do:
     * asking again with the same token is refused again.
     */
    private const array REFUSED = [
        'access_denied',
        'account_inactive',
        'ekm_access_denied',
        'invalid_auth',
        'invalid_token',
        'missing_scope',
        'no_permission',
        'not_allowed_token_type',
        'not_authed',
        'token_expired',
        'token_revoked',
    ];

    /** A refusal named the way Slack names one: a short word of lower-case letters and `_`. */
    private const string CODE = '/^[a-z_]{1,64}$/D';

    private const string IDLE = 'idle';
    private const string SETTLED = 'settled';
    private const string ASKING = 'asking';
    private const string WAITING = 'waiting';
    private const string STOPPED = 'stopped';

    private readonly Settings $settings;

    /** Whether the session is after a connection: idle, settled, asking, waiting to ask, or stopped. */
    private string $state = self::IDLE;

    /** Until when it waits before it asks again, in microseconds. */
    private int $until = 0;

    /** The connection the session acknowledges over. */
    private ?Socket $live = null;

    /** The connection that takes over from the live one once Slack greets it. */
    private ?Socket $fresh = null;

    /** The number of the last connection opened. */
    private int $links = 0;

    private int $failures = 0;

    /**
     * A session of the app whose app-level token is `token`, spreading its waits with draws from
     * `random`, the host's own source where none is given.
     */
    public function __construct(
        #[SensitiveParameter]
        private readonly Secret $token,
        ?Settings $settings = null,
        private readonly ?Randomizer $random = null,
    ) {
        $this->settings = $settings ?? new Settings();
    }

    /**
     * Starts the session: asks for a connection. A session that started already does nothing more.
     *
     * @return list<Effect>
     */
    public function start(): array
    {
        return $this->state === self::IDLE ? [$this->ask()] : [];
    }

    /**
     * The request that asks Slack for a connection: a `POST` to `apps.connections.open`, with the
     * app-level token as its bearer.
     */
    public function opening(): Request
    {
        return new Request(
            'POST',
            $this->settings->api . self::OPEN,
            [
                ['Content-Type', SecretText::of('application/x-www-form-urlencoded')],
                ['Authorization', SecretText::of('Bearer ')->thenSecret($this->token)],
            ],
            mostBytes: self::MOST_ANSWER_BYTES,
        );
    }

    /**
     * When `tick` is next to be called: the soonest of when the wait before asking again is over,
     * when the session gives up on a greeting, and when it asks for the connection that is to take
     * over. Nothing where none of them is to come.
     */
    public function deadline(): ?DateTimeImmutable
    {
        $soonest = array_filter(
            [
                $this->state === self::WAITING ? $this->until : null,
                $this->live?->greeting,
                $this->fresh?->greeting,
                $this->renewal(),
            ],
            static fn(?int $at): bool => $at !== null,
        );

        return Time::instant($soonest === [] ? null : min($soonest));
    }

    /**
     * What to do with what the request for a connection came to at `now`: connect where Slack
     * answered with an address, stop where it refused the token or the address is outside the
     * session's domains, and ask again after a wait otherwise, as long as Slack asked where it did.
     * An answer that comes while no request is out changes nothing.
     *
     * @return list<Effect>
     */
    public function answered(DateTimeInterface $now, #[SensitiveParameter] Response|Unanswered $answer): array
    {
        $at = Time::micros($now);
        if ($this->state !== self::ASKING) {
            return [];
        }
        $opened = $this->address($answer);
        if ($opened instanceof SecretText) {
            $this->state = self::SETTLED;
            ++$this->links;
            $socket = new Socket($this->links, Time::later($at, $this->settings->hello));
            if ($this->live === null) {
                $this->live = $socket;
            } else {
                $this->fresh = $socket;
            }

            return [Effect::connect($socket->link, $opened)];
        }
        if ($opened instanceof GatewayError) {
            return $this->stopped($opened);
        }
        $this->wait($at, $opened);

        return [];
    }

    /**
     * What to do with the text `frame` the connection `link` received at `now`. A frame that comes
     * over a connection the session no longer holds is that connection's last, and is not read.
     *
     * @return list<Effect>
     *
     * @throws GatewayError where the frame is not JSON, is larger or deeper than the session's
     *                      limits, names a member twice, or is not written as Slack writes one. The
     *                      session is then as it was.
     */
    public function received(DateTimeInterface $now, int $link, #[SensitiveParameter] string $frame): array
    {
        $at = Time::micros($now);
        if ($this->live?->link === $link) {
            $fresh = false;
        } elseif ($this->fresh?->link === $link) {
            $fresh = true;
        } else {
            return [];
        }
        $root = Frame::read($frame, $this->settings->limits);
        $kind = Frame::optional($root, 'type', Frame::text(...));
        $id = Frame::optional($root, 'envelope_id', Frame::text(...));
        if ($kind === 'hello') {
            $connections = Frame::optional($root, 'num_connections', Frame::count(...));

            return $this->greeted($at, $fresh, self::lifetime($root), $connections);
        }
        if ($kind === 'disconnect') {
            $reason = Frame::optional($root, 'reason', Frame::text(...));
            if ($reason === self::LINK_DISABLED) {
                return $this->stopped(new GatewayError(Kind::Disabled));
            }
            $this->ended($at, $link);

            return [Effect::close($link, self::CLOSE)];
        }
        if ($kind !== null && $id !== null) {
            return [Effect::envelope(self::enveloped($frame, $root, $kind, $id))];
        }

        return [];
    }

    /**
     * The frame that acknowledges the envelope `id`, carrying `payload`, a JSON value, where the
     * envelope accepts one. It goes over the connection the session holds, the newest Slack
     * greeted, whichever connection the envelope came by: one that came over a connection the
     * session has since closed is acknowledged over the one that took over, and where Slack does not
     * take it there, it delivers the envelope again, its retry attempt counted up.
     *
     * @return list<Effect>
     *
     * @throws GatewayError {@see Kind::NotReady} where no connection is open, and
     *                      {@see Kind::BadPayload} where `payload` is not JSON
     */
    public function acknowledge(#[SensitiveParameter] string $id, #[SensitiveParameter] ?string $payload = null): array
    {
        $live = $this->live ?? throw new GatewayError(Kind::NotReady);
        $carried = '';
        if ($payload !== null) {
            try {
                Frame::parse($payload, self::MOST_ANSWER_BYTES, $this->settings->limits->mostDepth());
            } catch (GatewayError $error) {
                throw new GatewayError(Kind::BadPayload, offset: $error->offset);
            }
            $carried = ',"payload":' . Frame::trimmed($payload);
        }

        return [Effect::send($live->link, SecretText::of('{"envelope_id":' . Json::quoted($id) . "{$carried}}"))];
    }

    /**
     * What to do now that the connection `link` closed, was lost or never opened: go on over the
     * one that was to take over from it, or ask for another after a wait. Slack keeps nothing of a
     * connection, so how it closed changes nothing. The end of a connection the session closed
     * itself, or no longer holds, changes nothing.
     *
     * @return list<Effect>
     */
    public function closed(DateTimeInterface $now, int $link): array
    {
        $this->ended(Time::micros($now), $link);

        return [];
    }

    /**
     * What to do now that the time is `now`: close a connection Slack did not greet in time, ask
     * for the connection that is to take over from one Slack is about to end, and ask for a
     * connection where the wait before asking again is over.
     *
     * @return list<Effect>
     */
    public function tick(DateTimeInterface $now): array
    {
        $at = Time::micros($now);
        $effects = [];
        foreach ([$this->fresh, $this->live] as $socket) {
            if ($socket?->greeting !== null && $socket->greeting <= $at) {
                $this->ended($at, $socket->link);
                $effects[] = Effect::close($socket->link, self::CLOSE);
            }
        }
        $renewal = $this->renewal();
        if ($renewal !== null && $renewal <= $at) {
            $effects[] = $this->ask();
        }
        if ($this->state === self::WAITING && $this->until <= $at) {
            $effects[] = $this->ask();
        }

        return $effects;
    }

    /**
     * Ends the session: closes every connection it holds.
     *
     * @return list<Effect>
     */
    public function stop(): array
    {
        return $this->stopped(null);
    }

    /** @return array{token: string, state: string, live: ?int, fresh: ?int} */
    public function __debugInfo(): array
    {
        return [
            'token' => $this->token->redacted(),
            'state' => $this->state,
            'live' => $this->live?->link,
            'fresh' => $this->fresh?->link,
        ];
    }

    /**
     * Its token would be written with it, so there is no serialised session: another is made with the token.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new LogicException('a session is not serialised: make another with the token');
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

    /** Asks for a connection. */
    private function ask(): Effect
    {
        $this->state = self::ASKING;

        return Effect::open($this->opening());
    }

    /**
     * When the session asks for the connection that is to take over from the one it holds: where
     * Slack said how long that one lasts, and the session is after no other.
     */
    private function renewal(): ?int
    {
        return $this->state === self::SETTLED && $this->fresh === null
            ? /* @infection-ignore-all equivalent: a settled session holds a connection */ $this->live?->renew
            : null;
    }

    /**
     * Slack greeted the connection the session holds, or the one that is to take over from it, at
     * `at`, saying it lasts about `lasts` microseconds. The one it took over from is closed.
     *
     * @return list<Effect>
     */
    private function greeted(int $at, bool $fresh, ?int $lasts, ?int $connections): array
    {
        $effects = [];
        if ($fresh && $this->live !== null && $this->fresh !== null) {
            $effects[] = Effect::close($this->live->link, self::CLOSE);
            $this->live = $this->fresh;
            $this->fresh = null;
        }
        if ($this->live !== null) {
            $this->live->greeting = null;
            $this->live->renew = $lasts === null ? null : $this->renewed($at, $lasts);
        }
        $this->failures = 0;
        $effects[] = Effect::hello($connections);

        return $effects;
    }

    /**
     * The connection `link` ended at `at`: the one that was to take over from it does, where it was
     * the one the session holds, and the session asks for another after a wait where none is left
     * to take over and it is not after one already.
     */
    private function ended(int $at, int $link): void
    {
        if ($this->live?->link === $link) {
            $this->live = $this->fresh;
            $this->fresh = null;
            if ($this->live === null && $this->state === self::SETTLED) {
                $this->wait($at, null);
            }
        } elseif ($this->fresh?->link === $link) {
            $this->fresh = null;
            $this->wait($at, null);
        }
    }

    /**
     * Stops for good, closing every connection the session holds, and says why where it was not
     * asked to.
     *
     * @return list<Effect>
     */
    private function stopped(?GatewayError $error): array
    {
        $this->state = self::STOPPED;
        $effects = [];
        foreach ([$this->live, $this->fresh] as $socket) {
            if ($socket !== null) {
                $effects[] = Effect::close($socket->link, self::CLOSE);
            }
        }
        $this->live = null;
        $this->fresh = null;
        if ($error !== null) {
            $effects[] = Effect::stop($error);
        }

        return $effects;
    }

    /**
     * Waits before asking again: as long as Slack `named`, in microseconds, where that is longer
     * than the session's own wait.
     */
    private function wait(int $at, ?int $named): void
    {
        $own = $this->settings->backoff->wait($this->failures, Drawn::of($this->random)) * 1000;
        $this->failures = min($this->failures + 1, Backoff::MOST_FAILURES);
        $this->state = self::WAITING;
        $this->until = Time::later($at, $named === null ? $own : max($named, $own));
    }

    /**
     * What `answer` says of the connection asked for: the address to connect to, why the session
     * stops, or how long Slack asked it to wait before it asks again, where it did.
     */
    private function address(#[SensitiveParameter] Response|Unanswered $answer): SecretText|GatewayError|int|null
    {
        if ($answer instanceof Unanswered) {
            return $answer === Unanswered::Refused ? new GatewayError(Kind::Unreachable) : null;
        }
        $status = $answer->status;
        if ($status === 401 || $status === 403) {
            return new GatewayError(Kind::Refused, status: $status);
        }
        if ($status === 429) {
            return Answer::retryAfter($answer);
        }
        if ($status < 200 || $status > 299) {
            return null;
        }
        $body = Answer::body($answer);
        if ($body === null) {
            return null;
        }
        try {
            $root = Frame::read($body, new Limits()->bytes(self::MOST_ANSWER_BYTES)->depth(16));
        } catch (GatewayError) {
            return null;
        }
        if (Frame::bool(Frame::member($root, 'ok')) !== true) {
            $code = Frame::text(Frame::member($root, 'error'));
            if ($code !== null && preg_match(self::CODE, $code) === 1) {
                if (\in_array($code, self::REFUSED, true)) {
                    return new GatewayError(Kind::Refused, status: $status, said: $code);
                }
                if ($code === 'ratelimited') {
                    return Answer::retryAfter($answer);
                }
            }

            return null;
        }
        $address = Frame::text(Frame::member($root, 'url'));
        $url = $address === null ? null : Address::read($address);
        if ($address === null || $url === null) {
            return null;
        }

        return Address::under($url, $this->settings->domains)
            ? self::ticketed($address)
            : new GatewayError(Kind::Outside);
    }

    /**
     * When a session greeted at `at` on a connection that lasts about `lasts` microseconds asks for
     * the one that is to take over: its margin before it ends, or halfway through where that is
     * sooner, and never for a connection shorter than {@see Session::SHORTEST_LIFETIME}.
     */
    private function renewed(int $at, int $lasts): ?int
    {
        return $lasts < self::SHORTEST_LIFETIME
            ? null
            : Time::later($at, $lasts - min($this->settings->renew, intdiv($lasts, 2)));
    }

    /** The envelope `root` is, of `kind`, by `id`. */
    private static function enveloped(
        #[SensitiveParameter]
        string $frame,
        Node $root,
        string $kind,
        #[SensitiveParameter]
        string $id,
    ): Envelope {
        $accepts = Frame::optional($root, 'accepts_response_payload', Frame::bool(...));
        $attempt = Frame::optional($root, 'retry_attempt', Frame::count(...));
        $reason = Frame::optional($root, 'retry_reason', Frame::text(...));

        return new Envelope(
            $id,
            $kind,
            Frame::raw($frame, Frame::member($root, 'payload')),
            $accepts ?? false,
            $attempt ?? 0,
            $reason === '' ? null : $reason,
        );
    }

    /**
     * How long Slack said in its greeting `root` that the connection lasts, in microseconds:
     * `debug_info.approximate_connection_time`, in seconds, where it is a whole number. Slack writes
     * it among what it writes to debug by, so one written otherwise is taken as unsaid rather than
     * refusing the greeting.
     */
    private static function lifetime(Node $root): ?int
    {
        $seconds = Frame::count(Frame::member(Frame::member($root, 'debug_info'), 'approximate_connection_time'));

        return $seconds === null
            ? null
            : min(
                $seconds,
                intdiv(
                    PHP_INT_MAX,
                    // @infection-ignore-all equivalent: a lifetime this long ends past the last instant
                    // from any time a session holds
                    1_000_000,
                ),
            ) * 1_000_000;
    }

    /** `address` with its query, which holds the connection's ticket, kept as a secret. */
    private static function ticketed(#[SensitiveParameter] string $address): SecretText
    {
        $mark = strpos($address, '?');

        return $mark === false
            ? SecretText::of($address)
            : SecretText::of(substr($address, 0, $mark + 1))->thenSecret(Secret::of(substr($address, $mark + 1)));
    }
}
