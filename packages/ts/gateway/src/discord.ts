// Discord's Gateway: a session that identifies as the bot, beats as often as Discord asks, resumes
// where it can, and hands over each event Discord dispatches.
//
// `Session` does no I/O. The caller opens the WebSocket at the address a `connect` effect names,
// hands over each text frame with `received` and the end of the connection with `closed`, and calls
// `tick` once the time `deadline` names has come. Each answers with the effects to carry out, in
// their order.
//
// A process that restarts takes the session up where the last one left it: it keeps what
// `resumable()` answers, ends the last with `suspend()` where it can, and starts the next with
// `Session.resumeFrom`, which resumes rather than identifying afresh, so no identification is spent
// and no event is missed.

import { Backoff, share } from '@nightworksio/lunarlight-backoff';
import {
    counted,
    debugQuoted,
    draw,
    longerThan,
    numbered,
    type Random,
    thrownAs,
    utf8,
} from '@nightworksio/lunarlight-shared';
import { quoted } from '@nightworksio/lunarlight-json';
import {
    inspectedAs,
    inspectedAsRedacted,
    Secret,
    SecretText,
    withoutCredentials,
} from '@nightworksio/lunarlight-secret';

import {
    AFRESH_FROM,
    AFRESH_SPREAD,
    BEAT,
    DISPATCH,
    FATAL,
    HEARTBEAT,
    HEARTBEAT_ACK,
    HELLO,
    IDENTIFY,
    INVALID_SESSION,
    MOST_SENT,
    RATE_WINDOW,
    RECONNECT,
    RESUME,
    SHORTEST_BEAT,
    UNRESUMABLE,
} from './discord/protocol.ts';
import { Sent } from './discord/sent.ts';
import { hostNames, queryOf, under, withQuery, wss } from './address.ts';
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
import { instant, later, millis } from './time.ts';

/**
 * Where a session connects where it was told nowhere else: version 10 of the Gateway, in JSON,
 * uncompressed. A bot that asks Discord's `GET /gateway/bot` first connects where that answers.
 */
export const GATEWAY = 'wss://gateway.discord.gg/?v=10&encoding=json';

/** The domain the Gateway is under, the only one where a session resumes unless it is told others. */
export const DOMAIN = 'discord.gg';

export { MOST_SENT, RATE_WINDOW } from './discord/protocol.ts';

/** The most bytes of one frame a session sends. Discord closes a connection that sends a longer one. */
export const MOST_PAYLOAD_BYTES = 4096;

/**
 * The close code a session closes with where it means to resume: any code but `1000` and `1001`
 * keeps the session on Discord's side, and this one is no code Discord sends itself.
 */
export const RESUMING_CLOSE = 4200;

/** The close code a session closes with where it ends the session on Discord's side. */
export const ENDING_CLOSE = 1000;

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
export const HELLO_WITHIN = 20_000;

/** The most a count of 32 bits is, as Rust's `u32`. */
const MOST_U32 = 0xff_ff_ff_ff;

/** The settings a session reads. */
interface Held {
    readonly gateway: string;
    readonly query: string | undefined;
    readonly domains: readonly string[];
    readonly backoff: Backoff;
    readonly hello: number;
    readonly limits: Limits;
    readonly callerWaits: boolean;
}

/** What an identification writes after its token, which no caller reads. */
let written: (identify: Identify) => string;
/** The settings as a session reads them, which no caller reads. */
let held: (settings: Settings) => Held;
/** The address a resumable session is to be resumed at, as a URL, for the session that takes it up. */
let address: (resumable: Resumable) => URL | undefined;

/** How the bot names itself to Discord when it identifies. */
export class Identify {
    readonly #intents: number;
    readonly #os: string;
    readonly #browser: string;
    readonly #device: string;
    readonly #shard: readonly [number, number] | undefined;

    /**
     * The bot, asking for the events of `intents`, Discord's bit field, as a library named
     * `lunarlight`, in one shard. A Worker knows no operating system, so it names none, as the Rust
     * crate does in WebAssembly. A `RangeError` where `intents` is no count.
     */
    constructor(
        intents: number,
        os = '',
        browser = 'lunarlight',
        device = 'lunarlight',
        shard?: readonly [number, number],
    ) {
        this.#intents = counted(intents, 'the intents');
        this.#os = os;
        this.#browser = browser;
        this.#device = device;
        this.#shard = shard;
    }

    /**
     * The same, naming the operating system, the library and the device as the caller says: Discord
     * shows none of them to anyone, and reads them for its own statistics.
     */
    properties(os: string, browser: string, device: string): Identify {
        return new Identify(this.#intents, os, browser, device, this.#shard);
    }

    /** The same, as shard `id` of `count`, where `id` is below `count` and both fit 32 bits. */
    shard(id: number, count: number): Identify | undefined {
        const fits = (value: number) => Number.isInteger(value) && value >= 0 && value <= MOST_U32;
        return fits(id) && fits(count) && id < count
            ? new Identify(this.#intents, this.#os, this.#browser, this.#device, [id, count])
            : undefined;
    }

    /** The intents it asks for. */
    intents(): number {
        return this.#intents;
    }

    static {
        written = (identify) => identify.#written();
    }

    /** The identification's data after its token: the intents, the properties and the shard. */
    #written(): string {
        const shard =
            this.#shard === undefined ? '' : `,"shard":[${this.#shard[0]},${this.#shard[1]}]`;
        return (
            `,"intents":${this.#intents},"properties":{"os":${quoted(this.#os)},` +
            `"browser":${quoted(this.#browser)},"device":${quoted(this.#device)}}${shard}}}`
        );
    }
}

/** Where a session connects and resumes, how long it waits before it connects again, and how much it reads. */
export class Settings {
    #gateway = GATEWAY;
    #query: string | undefined = 'v=10&encoding=json';
    #domains: readonly string[] = [DOMAIN];
    #backoff: Backoff = Backoff.STANDARD;
    #hello = HELLO_WITHIN;
    #limits: Limits = new Limits();
    #callerWaits = false;

    /**
     * The same, connecting first at `url`, as `GET /gateway/bot` answers it, with the query of
     * {@link GATEWAY} where it names none. A session resumes with the same query. `bad_url` where
     * `url` is not a `wss` URL with a host and no login.
     */
    gateway(url: string): Settings {
        const read = wss(url);
        const named = queryOf(read);
        const query = named ?? this.#query;
        return this.#with((settings) => {
            // A URL that names its query is written as it was read.
            settings.#gateway = withQuery(read, query);
            settings.#query = query;
        });
    }

    /**
     * The same, resuming under `names` alone, as where a proxy stands in front of Discord. A
     * `RangeError` names one that is not a host name.
     */
    domains(names: readonly string[]): Settings {
        const domains = hostNames(names);
        return this.#with((settings) => {
            settings.#domains = domains;
        });
    }

    /** The same, waiting before it connects again as `backoff` says. */
    backoff(backoff: Backoff): Settings {
        return this.#with((settings) => {
            settings.#backoff = backoff;
        });
    }

    /**
     * The same, closing a connection Discord has not greeted within `milliseconds` of the session
     * asking for it, and connecting again after a wait.
     */
    helloWithin(milliseconds: number): Settings {
        const hello = counted(milliseconds, 'the wait for a greeting');
        return this.#with((settings) => {
            settings.#hello = hello;
        });
    }

    /** The same, reading each frame within `limits`. */
    limits(limits: Limits): Settings {
        return this.#with((settings) => {
            settings.#limits = limits;
        });
    }

    /**
     * The same, leaving the wait before it connects again to the caller: a connection lost is told
     * with a wait of nothing, no wait grows from one loss to the next, and no draw is taken for one.
     * The session connects at the first `tick` after the loss, which the caller calls once its own
     * wait is over.
     *
     * The wait Discord itself asks for is kept: a session Discord says cannot be taken up again
     * identifies afresh no sooner than a second after it, and that wait is the one the loss is told
     * with.
     */
    callerWaits(): Settings {
        return this.#with((settings) => {
            settings.#callerWaits = true;
        });
    }

    static {
        held = (settings) => settings.#held();
    }

    /** What a session reads its settings as. */
    #held(): Held {
        return {
            gateway: this.#gateway,
            query: this.#query,
            domains: this.#domains,
            backoff: this.#backoff,
            hello: this.#hello,
            limits: this.#limits,
            callerWaits: this.#callerWaits,
        };
    }

    #with(change: (settings: Settings) => void): Settings {
        const settings = new Settings();
        settings.#gateway = this.#gateway;
        settings.#query = this.#query;
        settings.#domains = this.#domains;
        settings.#backoff = this.#backoff;
        settings.#hello = this.#hello;
        settings.#limits = this.#limits;
        settings.#callerWaits = this.#callerWaits;
        change(settings);
        return settings;
    }
}

/**
 * What a session needs to be taken up again, by this process or another: the session Discord took
 * up, the last sequence number it gave, and where it said to resume.
 *
 * The session id is a credential of sorts: with the token, it takes over the session and every
 * event Discord holds for it. So it is held as a `Secret`, and its string, its JSON and what Node's
 * inspector prints show it redacted: a caller that stores it writes each part, the id by `expose`,
 * and keeps it as it keeps the token.
 */
export class Resumable {
    readonly #id: Secret;
    readonly #sequence: number;
    readonly #url: URL | undefined;

    /**
     * The session `sessionId`, whose last sequence number is `sequence`, to be resumed at `url`, or
     * at the gateway where it is none. `bad_url` where `url` is not a `wss` URL with a host and no
     * login, and a `RangeError` where `sequence` is no count.
     */
    constructor(sessionId: Secret, sequence: number, url?: string) {
        this.#id = sessionId;
        this.#sequence = counted(sequence, 'the sequence');
        this.#url = url === undefined ? undefined : wss(url);
    }

    /** The session Discord took up. */
    sessionId(): Secret {
        return this.#id;
    }

    /** The last sequence number Discord gave. */
    sequence(): number {
        return this.#sequence;
    }

    /** Where Discord said to resume, where it said so somewhere the session would go. */
    url(): string | undefined {
        return this.#url?.href;
    }

    /** Where Discord said to resume, as a log shows it: without the URL's query. */
    #shown(): string | undefined {
        const url = this.url();
        return url === undefined ? undefined : withoutCredentials(url);
    }

    /** It with its session id redacted, written as the Rust crate's `Debug` writes it. */
    redacted(): string {
        const url = this.#shown();
        const written = url === undefined ? 'None' : `Some(${debugQuoted(url)})`;
        return `Resumable { id: ${this.#id.redacted()}, sequence: ${String(this.#sequence)}, url: ${written} }`;
    }

    /** It with its session id redacted. */
    toString(): string {
        return this.redacted();
    }

    /** It with its session id redacted: it is not written out whole by accident. */
    toJSON(): {
        readonly sessionId: string;
        readonly sequence: number;
        readonly url: string | null;
    } {
        return {
            sessionId: this.#id.redacted(),
            sequence: this.#sequence,
            url: this.#shown() ?? null,
        };
    }

    static {
        address = (resumable) => resumable.#url;
    }
}

inspectedAsRedacted(Resumable);

/**
 * One event Discord dispatched: its name, its sequence number and its data.
 *
 * The data is the JSON Discord wrote, as it wrote it. It holds whatever the event carries, an
 * interaction's token among it, so its string, its JSON and what Node's inspector prints show its
 * length and never what it says.
 */
export class Dispatch {
    readonly #name: string;
    readonly #sequence: number | undefined;
    readonly #data: string;

    constructor(name: string, sequence: number | undefined, data: string) {
        this.#name = name;
        this.#sequence = sequence;
        this.#data = data;
    }

    /** The event's name, such as `READY` or `INTERACTION_CREATE`. */
    name(): string {
        return this.#name;
    }

    /** Its sequence number, where Discord gave one. */
    sequence(): number | undefined {
        return this.#sequence;
    }

    /** Its data, the JSON Discord wrote as `d`, or `null` where it wrote none. */
    data(): string {
        return this.#data;
    }

    /** It with its data shown by its length, as the crate's `Debug` writes it. */
    redacted(): string {
        const sequence = this.#sequence === undefined ? 'None' : `Some(${this.#sequence})`;
        return `Dispatch { name: ${debugQuoted(this.#name)}, sequence: ${sequence}, data: ${this.#length()} }`;
    }

    /** It with its data shown by its length. */
    toString(): string {
        return this.redacted();
    }

    /** It with its data shown by its length. */
    toJSON(): { readonly name: string; readonly sequence: number | null; readonly data: string } {
        return {
            name: this.#name,
            sequence: this.#sequence ?? null,
            data: this.#length(),
        };
    }

    /** How long its data is, in words that agree with the number: `1 byte`, `2 bytes`. */
    #length(): string {
        const length = utf8(this.#data).length;
        return numbered(length, 'byte', 'bytes');
    }
}

inspectedAsRedacted(Dispatch);

/** What the caller does next, as a session tells it. */
export type Effect =
    /** Open a WebSocket at this address. What it receives goes to `received`, and its end to `closed`. */
    | { readonly act: 'connect'; readonly url: string }
    /** Send this text frame. An identification and a resumption carry the token, which it redacts. */
    | { readonly act: 'send'; readonly frame: SecretText }
    /** Close the WebSocket with this code. The session does not wait to be told it closed. */
    | { readonly act: 'close'; readonly code: number }
    /** Discord dispatched this event. `READY` and `RESUMED` say the session was taken up. */
    | { readonly act: 'dispatch'; readonly dispatch: Dispatch }
    /**
     * The connection was lost, as `cause` says, and the session connects again once `wait`
     * milliseconds are over: when `deadline` names.
     */
    | { readonly act: 'lost'; readonly cause: Lost; readonly wait: number }
    /** The session stopped, and reconnecting cannot help. */
    | { readonly act: 'stop'; readonly error: GatewayError };

/** The beats of one connection. */
interface Beat {
    /** How often, in milliseconds. */
    readonly every: number;
    /** When the next is due. */
    next: number;
    /** Whether Discord acknowledged the last. */
    acknowledged: boolean;
    /** Whether Discord took the session up on this connection. */
    ready: boolean;
}

/** Where a session is. */
type State =
    | { readonly at: 'idle' }
    | { readonly at: 'waiting'; readonly until: number }
    | { readonly at: 'greeting'; readonly until: number }
    | { readonly at: 'open'; readonly beat: Beat }
    | { readonly at: 'stopped' };

/**
 * One session with Discord's Gateway.
 *
 * It holds the token as a `Secret`, in a private field as every part of it is, so nothing that
 * prints it shows the token, and the source of random bytes its waits are spread with.
 */
export class Session {
    readonly #token: Secret;
    readonly #identify: Identify;
    readonly #settings: Held;
    readonly #random: Random | undefined;
    #state: State = { at: 'idle' };
    #sequence: number | undefined;
    #id: Secret | undefined;
    #resume: URL | undefined;
    /**
     * Whether the next connection takes the session up again: nothing, as no, before the first,
     * which has no session to take up.
     */
    #resuming: boolean | undefined;
    #failures = 0;
    #sent = new Sent();

    /**
     * A session for the bot whose token is `token`, identifying as `identify` says, spreading its
     * waits with draws from `random`, the host's own source where none is given.
     */
    constructor(
        token: Secret,
        identify: Identify,
        settings: Settings = new Settings(),
        random?: Random,
    ) {
        this.#token = token;
        this.#identify = identify;
        this.#settings = held(settings);
        this.#random = random;
    }

    /**
     * A session that takes up `resumable`, as another process left it: its first connection opens
     * where Discord said to resume, where that is under the session's domains, and resumes rather
     * than identifying. Where Discord will not have it, it identifies afresh, as any session does
     * whose resumption Discord refuses.
     */
    static resumeFrom(
        token: Secret,
        identify: Identify,
        settings: Settings,
        random: Random | undefined,
        resumable: Resumable,
    ): Session {
        const session = new Session(token, identify, settings, random);
        const url = address(resumable);
        session.#resume =
            url !== undefined && under(url, session.#settings.domains) ? url : undefined;
        session.#sequence = resumable.sequence();
        session.#id = resumable.sessionId();
        session.#resuming = true;
        return session;
    }

    /** Starts the session at `now`: connects to the gateway. A session that started already does nothing more. */
    start(now: Date): Effect[] {
        const at = millis(now);
        return this.#state.at === 'idle' ? this.#connect(at) : [];
    }

    /** Where the next connection opens: where Discord said to resume, while the session is taken up again there, or the gateway. */
    url(): string {
        return this.#resume !== undefined && this.#resuming
            ? withQuery(this.#resume, this.#settings.query)
            : this.#settings.gateway;
    }

    /** The last sequence number Discord gave, which a beat and a resumption carry. */
    sequence(): number | undefined {
        return this.#sequence;
    }

    /** The session Discord took up, where it did. */
    sessionId(): Secret | undefined {
        return this.#id;
    }

    /**
     * What another session needs to take this one up, where Discord took it up and gave a sequence
     * number, and it was not ended on Discord's side.
     */
    resumable(): Resumable | undefined {
        return this.#id === undefined || this.#sequence === undefined
            ? undefined
            : new Resumable(this.#id, this.#sequence, this.#resume?.href);
    }

    /**
     * How often the connection beats, in milliseconds, as Discord's greeting said: nothing before a
     * connection is greeted, and once it is lost.
     */
    beatEvery(): number | undefined {
        const state = this.#state;
        return state.at === 'open' ? state.beat.every : undefined;
    }

    /**
     * Whether Discord took the session up on the connection it holds: it dispatched `READY` or
     * `RESUMED` there. Not before, and not once the connection is lost.
     */
    takenUp(): boolean {
        const state = this.#state;
        return state.at === 'open' && state.beat.ready;
    }

    /**
     * When `tick` is next to be called: when the next beat is due, when the session gives up on a
     * greeting, or when it connects again. Nothing before it starts and once it stopped.
     */
    deadline(): Date | undefined {
        const state = this.#state;
        switch (state.at) {
            case 'waiting':
            case 'greeting':
                return instant(state.until);
            case 'open':
                return instant(state.beat.next);
            default:
                return undefined;
        }
    }

    /**
     * What to do with the text `frame` the connection received at `now`. A frame that comes while no
     * connection is open is the last connection's, and is not read.
     *
     * A `GatewayError` where the frame is not JSON, is larger or deeper than the session's limits,
     * names a member twice, or is not written as Discord writes one. The session is then as it was.
     */
    received(now: Date, frame: string): Effect[] {
        const at = millis(now);
        if (!this.#connected()) {
            return [];
        }
        const root = read(frame, this.#settings.limits);
        const op = count(member(root, 'op'));
        if (op === undefined) {
            throw new GatewayError('malformed', { offset: 0 });
        }
        const sequence = optional(root, 's', count);
        const name = optional(root, 't', textOf);
        const data = member(root, 'd');
        if (op === DISPATCH && name === undefined) {
            throw new GatewayError('malformed', { offset: 0 });
        }
        if (sequence !== undefined) {
            this.#sequence = sequence;
        }
        switch (op) {
            case HELLO:
                return this.#hello(at, data);
            case HEARTBEAT:
                return [this.#beat(at)];
            case HEARTBEAT_ACK:
                if (this.#state.at === 'open') {
                    this.#state.beat.acknowledged = true;
                }
                return [];
            case RECONNECT:
                return this.#reconnect(at, true, RESUMING_CLOSE, 0, { kind: 'asked' });
            case INVALID_SESSION: {
                if (boolOf(data) === true && this.#id !== undefined) {
                    return this.#reconnect(at, true, RESUMING_CLOSE, 0, { kind: 'invalid' });
                }
                const drawn = draw(this.#random);
                const afresh =
                    AFRESH_FROM +
                    (drawn === undefined ? AFRESH_SPREAD : share(AFRESH_SPREAD, drawn));
                return this.#reconnect(at, false, ENDING_CLOSE, afresh, { kind: 'invalid' });
            }
            case DISPATCH:
                // A dispatch names its type, as was checked before anything changed.
                return this.#dispatched(frame, String(name), sequence, data);
            default:
                return [];
        }
    }

    /**
     * What to do now that the connection closed with `code`, or was lost or never opened with none:
     * stop where reconnecting cannot help, start the session afresh where it cannot be taken up
     * again, and otherwise take it up again, each after a wait. The end of a connection the session
     * closed itself, or of one while none is open, changes nothing.
     */
    closed(now: Date, code?: number): Effect[] {
        const at = millis(now);
        if (code !== undefined && (!Number.isInteger(code) || code < 0 || code > 0xffff)) {
            throw new RangeError(`a close code is a number from 0 to 65535, not ${code}`);
        }
        if (!this.#connected()) {
            return [];
        }
        if (code !== undefined && FATAL.has(code)) {
            this.#state = { at: 'stopped' };
            return [{ act: 'stop', error: new GatewayError('closed', { closeCode: code }) }];
        }
        return this.#reconnect(
            at,
            code === undefined || !UNRESUMABLE.has(code),
            undefined,
            0,
            code === undefined ? { kind: 'closed' } : { kind: 'closed', code },
        );
    }

    /**
     * What to do now that the time is `now`: beat where a beat is due, or reconnect where Discord did
     * not acknowledge the last one or did not greet the connection in time, and connect where the
     * wait before connecting is over.
     */
    tick(now: Date): Effect[] {
        const at = millis(now);
        const state = this.#state;
        if (state.at === 'waiting' && state.until <= at) {
            return this.#connect(at);
        }
        if (state.at === 'greeting' && state.until <= at) {
            return this.#reconnect(at, true, RESUMING_CLOSE, 0, { kind: 'ungreeted' });
        }
        if (state.at === 'open' && state.beat.next <= at) {
            const { beat } = state;
            if (!beat.acknowledged) {
                return this.#reconnect(at, true, RESUMING_CLOSE, 0, { kind: 'unacknowledged' });
            }
            beat.next = later(at, beat.every);
            beat.acknowledged = false;
            return [this.#beat(at)];
        }
        return [];
    }

    /**
     * Sends `data`, a JSON value, as the payload of opcode `op`, such as a presence update (`3`) or a
     * request for a guild's members (`8`).
     *
     * A connection may send {@link MOST_SENT} frames in {@link RATE_WINDOW}, and the session holds
     * back room in each window for the beats it sends itself, so a caller that sends as fast as it
     * can never costs the connection a beat.
     *
     * A `GatewayError`: `not_ready` before Discord took the session up on this connection;
     * `reserved` for a heartbeat, an identification or a resumption, which the session sends itself;
     * `bad_payload` where `data` is not JSON; `oversized` where the frame would be longer than
     * {@link MOST_PAYLOAD_BYTES}; and `limited`, with how long until one more may go, where it would
     * pass the rate limit.
     */
    send(now: Date, op: number, data: string): Effect[] {
        const at = millis(now);
        if (!Number.isInteger(op) || op < 0 || op > 0xff) {
            throw new RangeError(`an opcode is a number from 0 to 255, not ${op}`);
        }
        const state = this.#state;
        if (state.at !== 'open' || !state.beat.ready) {
            throw new GatewayError('not_ready');
        }
        if ([HEARTBEAT, IDENTIFY, RESUME].includes(op)) {
            throw new GatewayError('reserved');
        }
        try {
            parse(data, MOST_PAYLOAD_BYTES, this.#settings.limits.mostDepth());
        } catch (error) {
            // What is not read is refused at the byte it is wrong at.
            const { kind, offset = 0 } = thrownAs(error, GatewayError);
            throw kind === 'too_large'
                ? new GatewayError('oversized')
                : new GatewayError('bad_payload', { offset });
        }
        const written = `{"op":${op},"d":${unspaced(data)}}`;
        if (longerThan(written, MOST_PAYLOAD_BYTES)) {
            throw new GatewayError('oversized');
        }
        const reserved = heldForBeats(state.beat.every);
        const wait = this.#sent.wait(at, reserved);
        if (wait !== undefined) {
            throw new GatewayError('limited', { retryAfter: wait });
        }
        return [this.#sending(at, SecretText.of(written))];
    }

    /**
     * Ends the session: closes the connection where one is open, with the code that ends the session
     * on Discord's side too, so it is not resumable any more.
     */
    stop(): Effect[] {
        const open = this.#connected();
        this.#state = { at: 'stopped' };
        this.#forget();
        return open ? [{ act: 'close', code: ENDING_CLOSE }] : [];
    }

    /**
     * Stops the session here and keeps it on Discord's side, for another to take up from what
     * `resumable()` answers: closes the connection where one is open, with the code that keeps the
     * session, and does nothing more.
     */
    suspend(): Effect[] {
        const open = this.#connected();
        this.#state = { at: 'stopped' };
        return open ? [{ act: 'close', code: RESUMING_CLOSE }] : [];
    }

    /** Whether a connection is open, greeted or not. */
    #connected(): boolean {
        return this.#state.at === 'greeting' || this.#state.at === 'open';
    }

    /** Forgets the session Discord took up. */
    #forget(): void {
        this.#id = undefined;
        this.#sequence = undefined;
        this.#resume = undefined;
    }

    /** Opens a connection where the session is to, at `at`, to be greeted within the bound its settings name. */
    #connect(at: number): Effect[] {
        this.#state = { at: 'greeting', until: later(at, this.#settings.hello) };
        this.#sent = new Sent();
        return [{ act: 'connect', url: this.url() }];
    }

    /**
     * Discord's greeting, which names how often to beat: the first beat at a share of the interval,
     * so bots that connected together do not all beat together, and the session named or taken up
     * again.
     */
    #hello(at: number, data: Node | undefined): Effect[] {
        const named = count(member(data, 'heartbeat_interval'));
        const every = Math.max(named === undefined || named === 0 ? BEAT : named, SHORTEST_BEAT);
        const drawn = draw(this.#random);
        const first = drawn === undefined ? every : share(every, drawn);
        this.#state = {
            at: 'open',
            beat: { every, next: later(at, first), acknowledged: true, ready: false },
        };
        return [this.#sending(at, this.#introduced())];
    }

    /**
     * The frame that names the session: a resumption, where the session is taken up again and
     * Discord gave it what that needs, or else an identification, which starts a session afresh.
     */
    #introduced(): SecretText {
        const resuming = this.#resuming;
        this.#resuming = false;
        if (resuming && this.#id !== undefined && this.#sequence !== undefined) {
            return SecretText.of(`{"op":${RESUME},"d":{"token":`)
                .andSecret(quotedSecret(this.#token))
                .and(',"session_id":')
                .andSecret(quotedSecret(this.#id))
                .and(`,"seq":${this.#sequence}}}`);
        }
        this.#forget();
        return SecretText.of(`{"op":${IDENTIFY},"d":{"token":`)
            .andSecret(quotedSecret(this.#token))
            .and(written(this.#identify));
    }

    /** An event Discord dispatched, read where it takes the session up. */
    #dispatched(
        frame: string,
        name: string,
        sequence: number | undefined,
        data: Node | undefined,
    ): Effect[] {
        if (name === 'READY' || name === 'RESUMED') {
            if (name === 'READY') {
                const id = textOf(member(data, 'session_id'));
                this.#id = id === undefined ? undefined : Secret.of(id);
                const resume = textOf(member(data, 'resume_gateway_url'));
                this.#resume = resume === undefined ? undefined : this.#followed(resume);
            }
            if (this.#state.at === 'open') {
                this.#state.beat.ready = true;
            }
            this.#failures = 0;
        }
        return [{ act: 'dispatch', dispatch: new Dispatch(name, sequence, raw(frame, data)) }];
    }

    /** The address `text` names, where it is a `wss` URL under the session's domains. */
    #followed(text: string): URL | undefined {
        try {
            const url = wss(text);
            return under(url, this.#settings.domains) ? url : undefined;
        } catch {
            return undefined;
        }
    }

    /** The beat, carrying the last sequence number Discord gave. */
    #beat(at: number): Effect {
        return this.#sending(
            at,
            SecretText.of(`{"op":${HEARTBEAT},"d":${this.#sequence ?? 'null'}}`),
        );
    }

    /** Sends `frame`, counting it against the rate limit. */
    #sending(at: number, frame: SecretText): Effect {
        this.#sent.add(at);
        return { act: 'send', frame };
    }

    /**
     * Closes the connection with `close` where it is the session's to close, and connects again
     * after a wait of at least `floor`: taking the session up again where `resume` and Discord gave it
     * one, and afresh otherwise. The caller is told the connection was lost for `cause`, and how long
     * the session waits.
     */
    #reconnect(
        at: number,
        resume: boolean,
        close: number | undefined,
        floor: number,
        cause: Lost,
    ): Effect[] {
        this.#resuming = resume && this.#id !== undefined;
        if (!this.#resuming) {
            this.#forget();
        }
        const wait = this.#waited(floor);
        this.#state = { at: 'waiting', until: later(at, wait) };
        const lost: Effect = { act: 'lost', cause, wait };
        return close === undefined ? [lost] : [{ act: 'close', code: close }, lost];
    }

    /**
     * How long the session waits before it connects again, at least `floor`: as its backoff says,
     * one loss more counted, or `floor` alone where the wait is the caller's.
     */
    #waited(floor: number): number {
        if (this.#settings.callerWaits) {
            return floor;
        }
        const wait = Math.max(
            this.#settings.backoff.wait(this.#failures, draw(this.#random)),
            floor,
        );
        this.#failures = Math.min(this.#failures + 1, MOST_U32);
        return wait;
    }

    /**
     * Where it is, with its token and its session's id redacted: its JSON, and what Node's
     * inspector prints.
     */
    toJSON(): {
        readonly token: string;
        readonly state: string;
        readonly sequence: number | null;
        readonly sessionId: string;
    } {
        return {
            token: this.#token.redacted(),
            state: this.#state.at,
            sequence: this.#sequence ?? null,
            sessionId: this.#id?.redacted() ?? 'none',
        };
    }
}

inspectedAs(Session, 'Session', (one) => one.toJSON());

/**
 * The frames a window holds back for the beats of a connection that beats `every` milliseconds: as
 * many as fall in the window, one for a beat Discord asks for, and one for the identification or
 * resumption.
 */
function heldForBeats(every: number): number {
    return Math.min(Math.floor(RATE_WINDOW / every) + 2, MOST_SENT);
}

/** `secret` written as a JSON string, derived from it: of the same name, bound to the same hosts. */
function quotedSecret(secret: Secret): Secret {
    return secret.derived(quoted(secret.expose()));
}
