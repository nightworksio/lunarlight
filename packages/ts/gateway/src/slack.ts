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
import {
    append,
    counted,
    cut,
    debugQuoted,
    draw,
    numbered,
    type Random,
    thrownAs,
    utf8,
} from '@nightworksio/lunarlight-shared';
import {
    Credential,
    type HttpRequest,
    type HttpResponse,
    type Unanswered,
    httpRequest,
    rateLimited,
    refusedBeforeSending,
    succeeded,
    unwritable,
} from '@nightworksio/lunarlight-http';
import { quoted } from '@nightworksio/lunarlight-json';
import {
    inspectedAs,
    inspectedAsRedacted,
    Secret,
    SecretText,
} from '@nightworksio/lunarlight-secret';

import { LINK_DISABLED, OPEN, REFUSED, SHORTEST_LIFETIME, isCode } from './slack/protocol.ts';
import { hostNames, under, wss } from './address.ts';
import { GatewayError } from './error.ts';
import type { Lost } from './lost.ts';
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
import { bodyText, retryAfter } from './http.ts';
import { instant, later, millis } from './time.ts';

/**
 * Where Slack's Web API is, with no `/` at its end, which the request for a connection goes to where
 * the session is told nowhere else.
 */
export const API = 'https://slack.com/api';

/** The domain Socket Mode's addresses are under, the only one a session connects to unless it is told others. */
export const DOMAIN = 'slack.com';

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
 * How long a session holds a connection at most, in milliseconds, unless it is told otherwise: where
 * Slack did not say how long it lasts, or said longer.
 *
 * A connection can die without a word, and where the host's sockets cannot ping, as a Worker's
 * cannot, nothing else tells. An hour is the lifetime Slack's documentation shows in its greeting,
 * and it says that connections are refreshed "once every few hours"
 * (https://docs.slack.dev/apis/events-api/using-socket-mode).
 */
export const MOST_LIFETIME = 3_600_000;

/** The most a count of 32 bits is, as Rust's `u32`. */
const MOST_U32 = 0xff_ff_ff_ff;

/** The settings a session reads. */
interface Held {
    readonly api: string;
    readonly agent: string | undefined;
    readonly domains: readonly string[];
    readonly backoff: Backoff;
    readonly hello: number;
    readonly renew: number;
    readonly lasts: number;
    readonly limits: Limits;
}

/** `api` as the base a method's name is written after: with one `/` at its end, whether it was written with one or not. */
function base(api: string): string {
    return api.endsWith('/') ? api : `${api}/`;
}

/** The settings as a session reads them, which no caller reads. */
let held: (settings: Settings) => Held;

/**
 * Where a session asks for a connection, who it says asks, where it connects, how long it waits, and
 * how much it reads.
 */
export class Settings {
    #api = base(API);
    #agent: string | undefined;
    #domains: readonly string[] = [DOMAIN];
    #backoff: Backoff = Backoff.STANDARD;
    #hello = HELLO_WITHIN;
    #renew = RENEW_BEFORE;
    #lasts = MOST_LIFETIME;
    #limits: Limits = new Limits();

    static {
        held = (settings) => ({
            api: settings.#api,
            agent: settings.#agent,
            domains: settings.#domains,
            backoff: settings.#backoff,
            hello: settings.#hello,
            renew: settings.#renew,
            lasts: settings.#lasts,
            limits: settings.#limits,
        });
    }

    /** The same, asking for a connection of the Web API at `api`, as where a proxy or a test server stands in for Slack's. */
    api(api: string): Settings {
        return this.#with((settings) => {
            settings.#api = base(api);
        });
    }

    /**
     * The same, the request for a connection saying it is sent by `agent` in its `User-Agent`, as an
     * app names itself in each request it sends Slack's Web API, so that Slack can tell its requests
     * apart from others' when it looks into them. A {@link GatewayError} of `bad_agent` where
     * `agent` is empty, or holds a character that is not printable ASCII, a space or a tab, or a
     * space or a tab at an end: the header would not carry it as it is written.
     */
    agent(agent: string): Settings {
        if (agent === '' || unwritable('User-Agent', agent) !== undefined) {
            throw new GatewayError('bad_agent');
        }
        return this.#with((settings) => {
            settings.#agent = agent;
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
     * The same, asking for the connection that is to take over `milliseconds` before the one held
     * ends, and never sooner than halfway through its lifetime.
     */
    renewBefore(milliseconds: number): Settings {
        const renew = counted(milliseconds, 'the margin before a connection ends');
        return this.#with((settings) => {
            settings.#renew = renew;
        });
    }

    /**
     * The same, holding a connection for `milliseconds` at most, however much longer Slack said it
     * lasts, and for that long where Slack did not say: the next is asked for as before an end Slack
     * named. Less than ten minutes is those ten. A host whose sockets cannot ping finds a connection
     * that died without a word by this alone.
     */
    lastsAtMost(milliseconds: number): Settings {
        const lasts = counted(milliseconds, 'the longest a connection is held');
        return this.#with((settings) => {
            settings.#lasts = lasts;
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
        settings.#agent = this.#agent;
        settings.#domains = this.#domains;
        settings.#backoff = this.#backoff;
        settings.#hello = this.#hello;
        settings.#renew = this.#renew;
        settings.#lasts = this.#lasts;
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
        const reason = this.#reason === undefined ? 'None' : `Some(${debugQuoted(this.#reason)})`;
        return (
            `Envelope { id: ${debugQuoted(this.#id)}, kind: ${debugQuoted(this.#kind)}, ` +
            `payload: ${this.#length()}, accepts_response_payload: ${this.#accepts}, ` +
            `retry_attempt: ${this.#attempt}, retry_reason: ${reason} }`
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
            payload: this.#length(),
            acceptsResponsePayload: this.#accepts,
            retryAttempt: this.#attempt,
            retryReason: this.#reason ?? null,
        };
    }

    /** How long its payload is, in words that agree with the number: `1 byte`, `2 bytes`. */
    #length(): string {
        const length = utf8(this.#payload).length;
        return numbered(length, 'byte', 'bytes');
    }
}

inspectedAsRedacted(Envelope);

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
    /**
     * The connection `link` was lost, or the one asked for was not had where `link` is undefined,
     * as `cause` says, and the session asks for another once `wait` milliseconds are over: when
     * `deadline` names. A connection lost while another takes over from it, or while the session
     * is after one already, is not waited for, and not told.
     */
    | {
          readonly act: 'lost';
          readonly link: number | undefined;
          readonly cause: Lost;
          readonly wait: number;
      }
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
    /** When the session asks for the connection that is to take over from it, once Slack greeted it. */
    renew: number | undefined;
}

/** What the request for a connection came to. */
type Opened =
    | { readonly at: SecretText }
    | { readonly stop: GatewayError }
    | { readonly again: number | undefined; readonly cause: Lost };

/**
 * One Socket Mode session of a Slack app.
 *
 * It holds the app-level token, checked as http's `Credential` checks one, in a private field as
 * every part of it is, and the source of random bytes its waits are spread with.
 *
 * Slack ends each connection after a while, and says in its greeting about how long, as
 * `debug_info.approximate_connection_time`, in seconds. A session asks for the next connection a
 * margin before then, {@link RENEW_BEFORE} unless it is told otherwise, and holds both while the new
 * one opens: Slack delivers over either, and every envelope is handed over whichever it came by. Once
 * Slack greets the new connection, the session closes the old one and acknowledges over the new
 * one, so nothing waits on a connection Slack is about to end. Where the new one cannot be had, the
 * old one serves on, and the session asks again after a wait.
 *
 * Where Slack does not say, or says longer, a connection is taken to last {@link MOST_LIFETIME},
 * or what the settings say: one that died without a word is then replaced as well, on a host that
 * cannot ping.
 *
 * A `disconnect` says that Slack is about to end the connection it comes over, some ten seconds
 * later where its reason is `warning`. The session asks for the next one after its shortest wait,
 * and hands over and acknowledges over the old one until Slack greets the new one or ends the old,
 * so that no time passes with no connection where Slack leaves any.
 */
export class Session {
    readonly #token: Credential;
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
     * `random`, the host's own source where none is given: a {@link GatewayError} of `bad_token`
     * where the token is empty, or holds a byte that is not printable ASCII or a space, or a space
     * at an end, as the header it is sent in would not carry it as it is.
     */
    constructor(token: Secret, settings: Settings = new Settings(), random?: Random) {
        try {
            this.#token = Credential.of(token);
        } catch {
            throw new GatewayError('bad_token');
        }
        this.#settings = held(settings);
        this.#random = random;
    }

    /** Starts the session: asks for a connection. A session that started already does nothing more. */
    start(): Effect[] {
        return this.#state.at === 'idle' ? this.#ask() : [];
    }

    /**
     * The request that asks Slack for a connection: a `POST` to `apps.connections.open`, naming who
     * sends it where the settings name an agent, with the app-level token as its bearer.
     */
    opening(): HttpRequest {
        const { agent } = this.#settings;
        return httpRequest({
            method: 'POST',
            url: SecretText.of(`${this.#settings.api}${OPEN}`),
            headers: [
                ['Content-Type', SecretText.of('application/x-www-form-urlencoded')],
                ...(agent === undefined ? [] : [['User-Agent', SecretText.of(agent)] as const]),
                ['Authorization', this.#token.under('Bearer')],
            ],
            mostBytes: MOST_ANSWER_BYTES,
        });
    }

    /**
     * When `tick` is next to be called: the soonest of when the wait before asking again is over,
     * when the session gives up on a greeting, and when it asks for the connection that is to take
     * over. Nothing where none of them is to come.
     */
    deadline(): Date | undefined {
        // At most one of them is ahead at a time: a wait has no connection to greet or renew beside
        // it, a connection is renewed once Slack greeted it, and the one that is to take over is
        // asked for once the one before it is greeted, which renews nothing.
        return instant(
            [
                this.#state.at === 'waiting' ? this.#state.until : undefined,
                this.#live?.greeting,
                this.#fresh?.greeting,
                this.#renewing()?.renew,
            ].find((at) => at !== undefined),
        );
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
        return [this.#wait(at, opened.again, undefined, opened.cause)];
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
            // One Slack greeted is the live one: the fresh one takes over once it is greeted.
            if (socket.greeting === undefined) {
                return this.#ending(at, link);
            }
            return [
                { act: 'close', link, code: CLOSE },
                ...this.#ended(at, link, { kind: 'asked' }),
            ];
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
                parse(payload, MOST_ANSWER_BYTES, this.#settings.limits.mostDepth());
            } catch (error) {
                // What is not read is refused at the byte it is wrong at.
                const { offset = 0 } = thrownAs(error, GatewayError);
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
     * What to do now that the connection `link` closed with `code`, or was lost or never opened with
     * none: go on over the one that was to take over from it, or ask for another after a wait. Slack
     * keeps nothing of a connection, so how it closed changes nothing but what the session says it
     * was lost for. The end of a connection the session closed itself, or no longer holds, changes
     * nothing.
     */
    closed(now: Date, link: number, code?: number): Effect[] {
        if (code !== undefined && (!Number.isInteger(code) || code < 0 || code > 0xffff)) {
            throw new RangeError(`a close code is a number from 0 to 65535, not ${code}`);
        }
        return this.#ended(
            millis(now),
            link,
            code === undefined ? { kind: 'closed' } : { kind: 'closed', code },
        );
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
                const lost = this.#ended(at, socket.link, { kind: 'ungreeted' });
                effects.push({ act: 'close', link: socket.link, code: CLOSE });
                append(effects, lost);
            }
        }
        const renewing = this.#renewing();
        if (renewing?.renew !== undefined && renewing.renew <= at) {
            renewing.renew = undefined;
            append(effects, this.#ask());
        }
        if (this.#state.at === 'waiting' && this.#state.until <= at) {
            append(effects, this.#ask());
        }
        return effects;
    }

    /** Ends the session: closes every connection it holds. */
    stop(): Effect[] {
        return this.#stopped(undefined);
    }

    /**
     * The connection the session holds, where the session is after no other: its `renew` is when
     * the session asks for the one that is to take over from it, once Slack greeted it.
     * A greeting Slack sends again on it while another is asked for or opens renews nothing.
     */
    #renewing(): Socket | undefined {
        return this.#state.at === 'settled' && this.#fresh === undefined ? this.#live : undefined;
    }

    /** Asks for a connection. */
    #ask(): Effect[] {
        this.#state = { at: 'asking' };
        return [{ act: 'open', request: this.opening() }];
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
        socket.renew = renewed(at, lasts, this.#settings);
        this.#failures = 0;
        effects.push({ act: 'hello', connections });
        return effects;
    }

    /**
     * Slack is about to end the connection `link`, which the session holds and serves on over:
     * another is asked for after a wait, where the session is after none already, and takes over from
     * it once greeted.
     */
    #ending(at: number, link: number): Effect[] {
        return this.#state.at === 'settled' && this.#fresh === undefined
            ? [this.#wait(at, undefined, link, { kind: 'asked' })]
            : [];
    }

    /**
     * The connection `link` ended at `at`, for `cause`: the one that was to take over from it does,
     * where it was the one the session holds, and the session asks for another after a wait where
     * none is left to take over and it is not after one already, which it says.
     */
    #ended(at: number, link: number, cause: Lost): Effect[] {
        if (this.#live?.link === link) {
            this.#live = this.#fresh;
            this.#fresh = undefined;
            return this.#live === undefined && this.#state.at === 'settled'
                ? [this.#wait(at, undefined, link, cause)]
                : [];
        }
        if (this.#fresh?.link === link) {
            this.#fresh = undefined;
            return [this.#wait(at, undefined, link, cause)];
        }
        return [];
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

    /**
     * Waits before asking again: as long as Slack `named`, where that is longer than the session's
     * own wait; and says so, with the connection `link` lost for `cause`.
     */
    #wait(at: number, named: number | undefined, link: number | undefined, cause: Lost): Effect {
        const own = this.#settings.backoff.wait(this.#failures, draw(this.#random));
        this.#failures = Math.min(this.#failures + 1, MOST_U32);
        const wait = named === undefined ? own : Math.max(named, own);
        this.#state = { at: 'waiting', until: later(at, wait) };
        return { act: 'lost', link, cause, wait };
    }

    /** What `answer` says of the connection asked for. */
    #address(answer: HttpResponse | Unanswered): Opened {
        if (typeof answer === 'string') {
            // Neither a request the policy refused nor one no client sends is answered by asking again.
            return refusedBeforeSending(answer)
                ? { stop: new GatewayError('unreachable') }
                : { again: undefined, cause: { kind: 'unanswered', unanswered: answer } };
        }
        const { status } = answer;
        const unaddressed = { again: undefined, cause: { kind: 'unaddressed', status } } as const;
        if (rateLimited(answer)) {
            return { ...unaddressed, again: retryAfter(answer) };
        }
        if (status === 401 || status === 403) {
            return { stop: new GatewayError('refused', { status }) };
        }
        if (!succeeded(answer)) {
            return unaddressed;
        }
        const body = bodyText(answer);
        if (body === undefined) {
            return unaddressed;
        }
        let root: Node;
        try {
            root = read(body, new Limits().bytes(MOST_ANSWER_BYTES).depth(16));
        } catch {
            return unaddressed;
        }
        if (boolOf(member(root, 'ok')) !== true) {
            return notOpened(answer, root);
        }
        const address = textOf(member(root, 'url'));
        if (address === undefined) {
            return unaddressed;
        }
        let url: URL;
        try {
            url = wss(address);
        } catch {
            return unaddressed;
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
            token: this.#token.secret().redacted(),
            state: this.#state.at,
            live: this.#live?.link ?? null,
            fresh: this.#fresh?.link ?? null,
        };
    }
}

inspectedAs(Session, 'Session', (one) => one.toJSON());

/**
 * What `answer`, whose body `root` says it is not `ok`, says of the connection asked for: the token
 * refused, a wait the rate limit asks for, or another try, naming the code Slack named where it is a
 * short word.
 */
function notOpened(answer: HttpResponse, root: Node): Opened {
    const named = textOf(member(root, 'error'));
    const code = named !== undefined && isCode(named) ? named : undefined;
    const { status } = answer;
    if (code !== undefined && REFUSED.has(code)) {
        return { stop: new GatewayError('refused', { status, answered: code }) };
    }
    return {
        again: code === 'ratelimited' ? retryAfter(answer) : undefined,
        cause:
            code === undefined
                ? { kind: 'unaddressed', status }
                : { kind: 'unaddressed', status, answered: code },
    };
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
 * When a session greeted at `at` on a connection Slack said lasts about `lasts`, or did not say, asks
 * for the one that is to take over: the margin of `settings` before it ends, or halfway through where
 * that is sooner. It ends when Slack said, and by the settings' longest lifetime where Slack said
 * later, nothing, or less than {@link SHORTEST_LIFETIME}.
 */
function renewed(at: number, lasts: number | undefined, settings: Held): number {
    const longest = Math.max(settings.lasts, SHORTEST_LIFETIME);
    const ends =
        lasts === undefined || lasts < SHORTEST_LIFETIME ? longest : Math.min(lasts, longest);
    return later(at, ends - Math.min(settings.renew, ends / 2));
}

/** `address` with its query, which holds the connection's ticket, kept as a secret. */
function ticketed(address: string): SecretText {
    const query = cut(address, '?');
    return query === undefined
        ? SecretText.of(address)
        : SecretText.of(`${query[0]}?`).andSecret(Secret.of(query[1]));
}
