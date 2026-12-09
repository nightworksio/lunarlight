// Slack's Socket Mode: a connection asked for with the app-level token, each envelope handed over
// to be acknowledged, the next connection asked for before Slack ends the one held, and a new one
// whenever Slack ends one anyway.
//
// `Session` does no I/O. The caller sends the request an `open` effect carries through any client
// and hands the answer to `answered`, opens a WebSocket as each `connect` effect says, keeping it by
// its link, hands over each text frame with `received` and the end of each connection with
// `closed`, each naming the connection, acknowledges each envelope with `acknowledge`, and calls
// `tick` once the time `deadline` names has come.

import { Backoff } from '@nightworksio/lunarlight-backoff';
import { debugQuoted, utf8 } from '@nightworksio/lunarlight-bytes';
import { quoted } from '@nightworksio/lunarlight-json';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { type Random, draw } from './draw.ts';
import { hostNames, under, wss } from './address.ts';
import { GatewayError } from './error.ts';
import {
    Limits,
    type Node,
    boolOf,
    count,
    member,
    optional,
    parse,
    raw,
    read,
    textOf,
    unspaced,
} from './frame.ts';
import {
    type HttpRequest,
    type HttpResponse,
    type Unanswered,
    bodyText,
    retryAfter,
} from './http.ts';
import { instant, later, millis } from './time.ts';

/** Where Slack's Web API is, which the request for a connection goes to where the session is told nowhere else. */
export const API = 'https://slack.com/api/';

/** The domain Socket Mode's addresses are under, the only one a session connects to unless it is told others. */
export const DOMAIN = 'slack.com';

/** The method of Slack's Web API that answers with an address to connect to. */
const OPEN = 'apps.connections.open';

/** The most bytes of the answer to the request for a connection that are read: a small object with one address in it. */
export const MOST_ANSWER_BYTES: number = 64 * 1024;

/** The close code a session closes with: Slack keeps nothing of a connection once it is gone. */
export const CLOSE = 1000;

/**
 * How long a session waits for Slack's greeting on a connection it opened, in milliseconds, unless
 * it is told otherwise.
 *
 * Slack greets a connection with its first frame, as soon as it is open, and delivers nothing over
 * it before then, so one that has said nothing for this long is held by something that is not
 * Slack, such as a proxy that took the socket and forwards nothing. Ten seconds, because what Slack
 * could not deliver meanwhile is not kept for long: it tries an event again a few times over some
 * minutes, and then drops it.
 */
export const HELLO_WITHIN = 10_000;

/**
 * How long before Slack ends a connection a session asks for the one that is to take over from it,
 * in milliseconds, unless it is told otherwise.
 *
 * Slack says about how long a connection lasts, and no more precisely than that, so the margin is
 * wide: five minutes against a lifetime of hours costs one connection opened that much early, while
 * one opened too late leaves the app with none until it is.
 */
export const RENEW_BEFORE = 300_000;

/**
 * The shortest lifetime of a connection that a session renews before it ends. Slack limits how often
 * a connection may be asked for, and a session that renewed one of a few seconds would ask that
 * often; one that is to last less than this is left for Slack to end.
 */
const SHORTEST_LIFETIME = 600_000;

/** The reason a disconnect gives where Socket Mode was turned off for the app. */
const LINK_DISABLED = 'link_disabled';

/**
 * The error codes with which Slack refuses the token itself, or what it is allowed to do: asking
 * again with the same token is refused again.
 */
const REFUSED: ReadonlySet<string> = new Set([
    'invalid_auth',
    'not_authed',
    'account_inactive',
    'token_revoked',
    'token_expired',
    'not_allowed_token_type',
    'missing_scope',
    'no_permission',
]);

/** A refusal named the way Slack names one: a short word of lower-case letters and `_`. */
const CODE = /^[a-z_]{1,64}$/;

/** The most a count of 32 bits is, as Rust's `u32`. */
const MOST_U32 = 0xff_ff_ff_ff;

/** The settings a session reads. */
interface Held {
    readonly api: string;
    readonly domains: readonly string[];
    readonly backoff: Backoff;
    readonly hello: number;
    readonly renew: number;
    readonly limits: Limits;
}

/** The settings as a session reads them, which no caller reads. */
let held: (settings: Settings) => Held;

/** Where a session asks for a connection, where it connects, how long it waits, and how much it reads. */
export class Settings {
    #api = API;
    #domains: readonly string[] = [DOMAIN];
    #backoff: Backoff = Backoff.STANDARD;
    #hello = HELLO_WITHIN;
    #renew = RENEW_BEFORE;
    #limits: Limits = new Limits();

    static {
        held = (settings) => ({
            api: settings.#api,
            domains: settings.#domains,
            backoff: settings.#backoff,
            hello: settings.#hello,
            renew: settings.#renew,
            limits: settings.#limits,
        });
    }

    /** The same, asking for a connection of the Web API at `api`, as where a proxy or a test server stands in for Slack's. */
    api(api: string): Settings {
        return this.#with((settings) => {
            settings.#api = api.endsWith('/') ? api : `${api}/`;
        });
    }

    /** The same, connecting under `names` alone. A `RangeError` names one that is not a host name. */
    domains(names: readonly string[]): Settings {
        const domains = hostNames(names);
        return this.#with((settings) => {
            settings.#domains = domains;
        });
    }

    /** The same, waiting before it asks again as `backoff` says. */
    backoff(backoff: Backoff): Settings {
        return this.#with((settings) => {
            settings.#backoff = backoff;
        });
    }

    /**
     * The same, closing a connection Slack has not greeted within `milliseconds` of the session
     * connecting, and asking for another after a wait.
     */
    helloWithin(milliseconds: number): Settings {
        const hello = counted(milliseconds, 'the wait for a greeting');
        return this.#with((settings) => {
            settings.#hello = hello;
        });
    }

    /**
     * The same, asking for the connection that is to take over `milliseconds` before Slack said the
     * one held ends, and never sooner than halfway through its lifetime.
     */
    renewBefore(milliseconds: number): Settings {
        const renew = counted(milliseconds, 'the margin before a connection ends');
        return this.#with((settings) => {
            settings.#renew = renew;
        });
    }

    /** The same, reading each frame within `limits`. */
    limits(limits: Limits): Settings {
        return this.#with((settings) => {
            settings.#limits = limits;
        });
    }

    #with(change: (settings: Settings) => void): Settings {
        const settings = new Settings();
        settings.#api = this.#api;
        settings.#domains = this.#domains;
        settings.#backoff = this.#backoff;
        settings.#hello = this.#hello;
        settings.#renew = this.#renew;
        settings.#limits = this.#limits;
        change(settings);
        return settings;
    }
}

/**
 * One delivery Slack made over the connection, which the caller acknowledges by its id within three
 * seconds, or Slack delivers it again.
 *
 * The payload is the JSON Slack wrote, as it wrote it. It holds whatever the delivery carries, a
 * `response_url` that answers as the app among it, so its string, its JSON and what Node's inspector
 * prints show its length and never what it says.
 */
export class Envelope {
    readonly #id: string;
    readonly #kind: string;
    readonly #payload: string;
    readonly #accepts: boolean;
    readonly #attempt: number;
    readonly #reason: string | undefined;

    constructor(
        id: string,
        kind: string,
        payload: string,
        accepts: boolean,
        attempt: number,
        reason: string | undefined,
    ) {
        this.#id = id;
        this.#kind = kind;
        this.#payload = payload;
        this.#accepts = accepts;
        this.#attempt = attempt;
        this.#reason = reason;
    }

    /** The id the acknowledgement names. */
    id(): string {
        return this.#id;
    }

    /** What it delivers: `events_api`, `slash_commands`, `interactive`, or a kind Slack adds. */
    kind(): string {
        return this.#kind;
    }

    /** The payload, the JSON Slack wrote, or `null` where it wrote none. */
    payload(): string {
        return this.#payload;
    }

    /** Whether the acknowledgement may carry an answer, as for a slash command. */
    acceptsResponsePayload(): boolean {
        return this.#accepts;
    }

    /**
     * How many times Slack delivered it before, unacknowledged: 0 for the first delivery. A caller
     * that acted on an earlier delivery does not act again.
     */
    retryAttempt(): number {
        return this.#attempt;
    }

    /** Why Slack delivered it again, where it did. */
    retryReason(): string | undefined {
        return this.#reason;
    }

    /** It with its payload shown by its length, as the crate's `Debug` writes it. */
    redacted(): string {
        return (
            `Envelope { id: ${debugQuoted(this.#id)}, kind: ${debugQuoted(this.#kind)}, ` +
            `payload: ${utf8(this.#payload).length} bytes, accepts_response_payload: ${this.#accepts}, ` +
            `retry_attempt: ${this.#attempt}, retry_reason: ${this.#reason === undefined ? 'None' : `Some(${debugQuoted(this.#reason)})`} }`
        );
    }

    /** It with its payload shown by its length. */
    toString(): string {
        return this.redacted();
    }

    /** It with its payload shown by its length. */
    toJSON(): Readonly<Record<string, unknown>> {
        return {
            id: this.#id,
            kind: this.#kind,
            payload: `${utf8(this.#payload).length} bytes`,
            acceptsResponsePayload: this.#accepts,
            retryAttempt: this.#attempt,
            retryReason: this.#reason ?? null,
        };
    }
}

Object.defineProperty(Envelope.prototype, Symbol.for('nodejs.util.inspect.custom'), {
    value(this: Envelope): string {
        return this.redacted();
    },
});

/**
 * What the caller does next, as a session tells it. A session holds two connections while it
 * renews one, so each effect that concerns a connection names it by its link, the number the
 * session gave it: the first is 1, and each after it one more.
 */
export type Effect =
    /** Send this request, and hand what it came to to `answered`. */
    | { readonly act: 'open'; readonly request: HttpRequest }
    /** Open a WebSocket at this address, as this connection. Its query holds a ticket, which it redacts. */
    | { readonly act: 'connect'; readonly link: number; readonly address: SecretText }
    /** Send this text frame over this connection. */
    | { readonly act: 'send'; readonly link: number; readonly frame: SecretText }
    /** Close this connection with this code. The session does not wait to be told it closed. */
    | { readonly act: 'close'; readonly link: number; readonly code: number }
    /** Slack greeted a connection, ready to deliver, saying how many the app holds where it did. */
    | { readonly act: 'hello'; readonly connections: number | undefined }
    /** Slack delivered this envelope, which the caller acknowledges. */
    | { readonly act: 'envelope'; readonly envelope: Envelope }
    /** The session stopped, and asking again cannot help. */
    | { readonly act: 'stop'; readonly error: GatewayError };

/** Whether a session is after a connection. */
type State =
    | { readonly at: 'idle' }
    | { readonly at: 'settled' }
    | { readonly at: 'asking' }
    | { readonly at: 'waiting'; readonly until: number }
    | { readonly at: 'stopped' };

/** One connection a session opened. */
interface Socket {
    readonly link: number;
    /** Until when the session waits for Slack's greeting, or nothing once Slack greeted it. */
    greeting: number | undefined;
    /** When the session asks for the connection that is to take over from it, where Slack said how long it lasts. */
    renew: number | undefined;
}

/** What the request for a connection came to. */
type Opened =
    | { readonly at: SecretText }
    | { readonly stop: GatewayError }
    | { readonly again: number | undefined };

/**
 * One Socket Mode session of a Slack app.
 *
 * It holds the app-level token as a `Secret`, in a private field as every part of it is, and the
 * source of random bytes its waits are spread with.
 *
 * Slack ends each connection after a while, and says in its greeting about how long, as
 * `debug_info.approximate_connection_time`, in seconds. A session asks for the next connection a
 * margin before then, {@link RENEW_BEFORE} unless it is told otherwise, and holds both while the new
 * one opens: Slack delivers over either, and every envelope is handed over whichever it came by. Once
 * Slack greets the new connection, the session closes the old one and acknowledges over the new
 * one, so nothing waits on a connection Slack is about to end. Where the new one cannot be had, the
 * old one serves on, and the session asks again after a wait.
 */
export class Session {
    readonly #token: Secret;
    readonly #settings: Held;
    readonly #random: Random | undefined;
    #state: State = { at: 'idle' };
    /** The connection the session acknowledges over. */
    #live: Socket | undefined;
    /** The connection that takes over from the live one once Slack greets it. */
    #fresh: Socket | undefined;
    /** The number of the last connection opened. */
    #links = 0;
    #failures = 0;

    /**
     * A session of the app whose app-level token is `token`, spreading its waits with draws from
     * `random`, the host's own source where none is given.
     */
    constructor(token: Secret, settings: Settings = new Settings(), random?: Random) {
        this.#token = token;
        this.#settings = held(settings);
        this.#random = random;
    }

    /** Starts the session: asks for a connection. A session that started already does nothing more. */
    start(): Effect[] {
        return this.#state.at === 'idle' ? this.#ask() : [];
    }

    /** The request that asks Slack for a connection: a `POST` to `apps.connections.open`, with the app-level token as its bearer. */
    opening(): HttpRequest {
        return {
            method: 'POST',
            url: `${this.#settings.api}${OPEN}`,
            headers: [
                ['Content-Type', SecretText.of('application/x-www-form-urlencoded')],
                ['Authorization', SecretText.of('Bearer ').thenSecret(this.#token)],
            ],
            mostBytes: MOST_ANSWER_BYTES,
        };
    }

    /**
     * When `tick` is next to be called: the soonest of when the wait before asking again is over,
     * when the session gives up on a greeting, and when it asks for the connection that is to take
     * over. Nothing where none of them is to come.
     */
    deadline(): Date | undefined {
        const soonest = [
            this.#state.at === 'waiting' ? this.#state.until : undefined,
            this.#live?.greeting,
            this.#fresh?.greeting,
            this.#renewing()?.renew,
        ].filter((at) => at !== undefined);
        return instant(soonest.length === 0 ? undefined : Math.min(...soonest));
    }

    /**
     * What to do with what the request for a connection came to at `now`: connect where Slack
     * answered with an address, stop where it refused the token or the address is outside the
     * session's domains, and ask again after a wait otherwise, as long as Slack asked where it did.
     * An answer that comes while no request is out changes nothing.
     */
    answered(now: Date, answer: HttpResponse | Unanswered): Effect[] {
        const at = millis(now);
        if (this.#state.at !== 'asking') {
            return [];
        }
        const opened = this.#address(answer);
        if ('at' in opened) {
            this.#state = { at: 'settled' };
            this.#links++;
            const socket: Socket = {
                link: this.#links,
                greeting: later(at, this.#settings.hello),
                renew: undefined,
            };
            if (this.#live === undefined) {
                this.#live = socket;
            } else {
                this.#fresh = socket;
            }
            return [{ act: 'connect', link: socket.link, address: opened.at }];
        }
        if ('stop' in opened) {
            return this.#stopped(opened.stop);
        }
        this.#wait(at, opened.again);
        return [];
    }

    /**
     * What to do with the text `frame` the connection `link` received at `now`. A frame that comes
     * over a connection the session no longer holds is that connection's last, and is not read.
     *
     * A `GatewayError` where the frame is not JSON, is larger or deeper than the session's limits,
     * names a member twice, or is not written as Slack writes one. The session is then as it was.
     */
    received(now: Date, link: number, frame: string): Effect[] {
        const at = millis(now);
        let socket: Socket;
        if (this.#live?.link === link) {
            socket = this.#live;
        } else if (this.#fresh?.link === link) {
            socket = this.#fresh;
        } else {
            return [];
        }
        const root = read(frame, this.#settings.limits);
        const kind = optional(root, 'type', textOf);
        const id = optional(root, 'envelope_id', textOf);
        if (kind === 'hello') {
            const connections = optional(root, 'num_connections', count);
            return this.#greeted(at, socket, lifetime(root), connections);
        }
        if (kind === 'disconnect') {
            const reason = optional(root, 'reason', textOf);
            if (reason === LINK_DISABLED) {
                return this.#stopped(new GatewayError('disabled'));
            }
            this.#ended(at, link);
            return [{ act: 'close', link, code: CLOSE }];
        }
        if (kind !== undefined && id !== undefined) {
            return [{ act: 'envelope', envelope: enveloped(frame, root, kind, id) }];
        }
        return [];
    }

    /**
     * The frame that acknowledges the envelope `id`, carrying `payload`, a JSON value, where the
     * envelope accepts one. It goes over the connection the session holds, the newest Slack greeted,
     * whichever connection the envelope came by: one that came over a connection the session has
     * since closed is acknowledged over the one that took over, and where Slack does not take it
     * there, it delivers the envelope again, its retry attempt counted up.
     *
     * A `GatewayError`: `not_ready` where no connection is open, and `bad_payload` where `payload`
     * is not JSON.
     */
    acknowledge(id: string, payload?: string): Effect[] {
        const live = this.#live;
        if (live === undefined) {
            throw new GatewayError('not_ready');
        }
        let carried = '';
        if (payload !== undefined) {
            try {
                parse(payload, MOST_ANSWER_BYTES, this.#settings.limits.depth);
            } catch (error) {
                // What is not read is refused at the byte it is wrong at.
                const { offset = 0 } = error as GatewayError;
                throw new GatewayError('bad_payload', { offset });
            }
            carried = `,"payload":${unspaced(payload)}`;
        }
        return [
            {
                act: 'send',
                link: live.link,
                frame: SecretText.of(`{"envelope_id":${quoted(id)}${carried}}`),
            },
        ];
    }

    /**
     * What to do now that the connection `link` closed, was lost or never opened: go on over the one
     * that was to take over from it, or ask for another after a wait. Slack keeps nothing of a
     * connection, so how it closed changes nothing. The end of a connection the session closed
     * itself, or no longer holds, changes nothing.
     */
    closed(now: Date, link: number): Effect[] {
        this.#ended(millis(now), link);
        return [];
    }

    /**
     * What to do now that the time is `now`: close a connection Slack did not greet in time, ask for
     * the connection that is to take over from one Slack is about to end, and ask for a connection
     * where the wait before asking again is over.
     */
    tick(now: Date): Effect[] {
        const at = millis(now);
        const effects: Effect[] = [];
        for (const socket of [this.#fresh, this.#live]) {
            if (socket?.greeting !== undefined && socket.greeting <= at) {
                this.#ended(at, socket.link);
                effects.push({ act: 'close', link: socket.link, code: CLOSE });
            }
        }
        const renewing = this.#renewing();
        if (renewing?.renew !== undefined && renewing.renew <= at) {
            renewing.renew = undefined;
            effects.push(...this.#ask());
        }
        if (this.#state.at === 'waiting' && this.#state.until <= at) {
            effects.push(...this.#ask());
        }
        return effects;
    }

    /** Ends the session: closes every connection it holds. */
    stop(): Effect[] {
        return this.#stopped(undefined);
    }

    /** Asks for a connection. */
    #ask(): Effect[] {
        this.#state = { at: 'asking' };
        return [{ act: 'open', request: this.opening() }];
    }

    /**
     * The connection the session holds, where the session is after no other: its `renew` is when
     * the session asks for the one that is to take over from it, where Slack said how long it lasts.
     */
    #renewing(): Socket | undefined {
        return this.#state.at === 'settled' && this.#fresh === undefined ? this.#live : undefined;
    }

    /**
     * Slack greeted `socket`, the connection the session holds or the one that is to take over from
     * it, at `at`, saying it lasts about `lasts`. The one it took over from is closed, and `socket`
     * is the one the session holds.
     */
    #greeted(
        at: number,
        socket: Socket,
        lasts: number | undefined,
        connections: number | undefined,
    ): Effect[] {
        const effects: Effect[] = [];
        if (socket === this.#fresh && this.#live !== undefined) {
            effects.push({ act: 'close', link: this.#live.link, code: CLOSE });
            this.#live = socket;
            this.#fresh = undefined;
        }
        socket.greeting = undefined;
        socket.renew = lasts === undefined ? undefined : renewed(at, lasts, this.#settings.renew);
        this.#failures = 0;
        effects.push({ act: 'hello', connections });
        return effects;
    }

    /**
     * The connection `link` ended at `at`: the one that was to take over from it does, where it was
     * the one the session holds, and the session asks for another after a wait where none is left to
     * take over and it is not after one already.
     */
    #ended(at: number, link: number): void {
        if (this.#live?.link === link) {
            this.#live = this.#fresh;
            this.#fresh = undefined;
            if (this.#live === undefined && this.#state.at === 'settled') {
                this.#wait(at, undefined);
            }
        } else if (this.#fresh?.link === link) {
            this.#fresh = undefined;
            this.#wait(at, undefined);
        }
    }

    /** Stops for good, closing every connection the session holds, and says why where it was not asked to. */
    #stopped(error: GatewayError | undefined): Effect[] {
        this.#state = { at: 'stopped' };
        const effects: Effect[] = [this.#live, this.#fresh]
            .filter((socket) => socket !== undefined)
            .map((socket) => ({ act: 'close', link: socket.link, code: CLOSE }));
        this.#live = undefined;
        this.#fresh = undefined;
        if (error !== undefined) {
            effects.push({ act: 'stop', error });
        }
        return effects;
    }

    /** Waits before asking again: as long as Slack `named`, where that is longer than the session's own wait. */
    #wait(at: number, named: number | undefined): void {
        const own = this.#settings.backoff.wait(this.#failures, draw(this.#random));
        this.#failures = Math.min(this.#failures + 1, MOST_U32);
        this.#state = {
            at: 'waiting',
            until: later(at, named === undefined ? own : Math.max(named, own)),
        };
    }

    /** What `answer` says of the connection asked for. */
    #address(answer: HttpResponse | Unanswered): Opened {
        if ('unanswered' in answer) {
            return answer.unanswered === 'refused'
                ? { stop: new GatewayError('unreachable') }
                : { again: undefined };
        }
        const { status } = answer;
        if (status === 401 || status === 403) {
            return { stop: new GatewayError('refused', { status }) };
        }
        if (status === 429) {
            return { again: retryAfter(answer) };
        }
        if (status < 200 || status > 299) {
            return { again: undefined };
        }
        const body = bodyText(answer);
        if (body === undefined) {
            return { again: undefined };
        }
        let root: Node;
        try {
            root = read(body, new Limits(MOST_ANSWER_BYTES, 16));
        } catch {
            return { again: undefined };
        }
        if (boolOf(member(root, 'ok')) !== true) {
            return notOpened(answer, root);
        }
        const address = textOf(member(root, 'url'));
        if (address === undefined) {
            return { again: undefined };
        }
        let url: URL;
        try {
            url = wss(address);
        } catch {
            return { again: undefined };
        }
        return under(url, this.#settings.domains)
            ? { at: ticketed(address) }
            : { stop: new GatewayError('outside') };
    }

    /**
     * Where it is, with its token redacted, and the number of each connection it holds: its JSON,
     * and what Node's inspector prints.
     */
    toJSON(): {
        readonly token: string;
        readonly state: string;
        readonly live: number | null;
        readonly fresh: number | null;
    } {
        return {
            token: this.#token.redacted(),
            state: this.#state.at,
            live: this.#live?.link ?? null,
            fresh: this.#fresh?.link ?? null,
        };
    }
}

Object.defineProperty(Session.prototype, Symbol.for('nodejs.util.inspect.custom'), {
    value(
        this: Session,
        _depth: number,
        options: object,
        inspect: (value: unknown, options: object) => string,
    ): string {
        return `Session ${inspect(this.toJSON(), options)}`;
    },
});

/**
 * What `answer`, whose body `root` says it is not `ok`, says of the connection asked for: the token
 * refused, a wait the rate limit asks for, or another try.
 */
function notOpened(answer: HttpResponse, root: Node): Opened {
    const code = textOf(member(root, 'error'));
    if (code !== undefined && CODE.test(code)) {
        if (REFUSED.has(code)) {
            return { stop: new GatewayError('refused', { status: answer.status, said: code }) };
        }
        if (code === 'ratelimited') {
            return { again: retryAfter(answer) };
        }
    }
    return { again: undefined };
}

/** The envelope `root` is, of `kind`, by `id`. */
function enveloped(frame: string, root: Node, kind: string, id: string): Envelope {
    const accepts = optional(root, 'accepts_response_payload', boolOf);
    const attempt = optional(root, 'retry_attempt', count);
    const reason = optional(root, 'retry_reason', textOf);
    return new Envelope(
        id,
        kind,
        raw(frame, member(root, 'payload')),
        accepts ?? false,
        attempt ?? 0,
        reason === '' ? undefined : reason,
    );
}

/**
 * How long Slack said in its greeting `root` that the connection lasts, in milliseconds:
 * `debug_info.approximate_connection_time`, in seconds, where it is a whole number. Slack writes it
 * among what it writes to debug by, so one written otherwise is taken as unsaid rather than refusing
 * the greeting.
 */
function lifetime(root: Node): number | undefined {
    const seconds = count(member(member(root, 'debug_info'), 'approximate_connection_time'));
    return seconds === undefined ? undefined : seconds * 1000;
}

/**
 * When a session greeted at `at` on a connection that lasts about `lasts` asks for the one that is
 * to take over: `renew` before it ends, or halfway through where that is sooner, and never for a
 * connection shorter than {@link SHORTEST_LIFETIME}.
 */
function renewed(at: number, lasts: number, renew: number): number | undefined {
    return lasts < SHORTEST_LIFETIME ? undefined : later(at, lasts - Math.min(renew, lasts / 2));
}

/** `address` with its query, which holds the connection's ticket, kept as a secret. */
function ticketed(address: string): SecretText {
    const mark = address.indexOf('?');
    return mark < 0
        ? SecretText.of(address)
        : SecretText.of(address.slice(0, mark + 1)).thenSecret(Secret.of(address.slice(mark + 1)));
}

/** `value`, where it is a count: a `RangeError` naming `what` otherwise. */
function counted(value: number, what: string): number {
    if (!Number.isSafeInteger(value) || value < 0) {
        throw new RangeError(`${what} is a count, not ${value}`);
    }
    return value;
}
