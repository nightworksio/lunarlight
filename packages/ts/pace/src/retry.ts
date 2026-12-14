// When a request that failed is sent again, and how long it waits first.

import { Backoff, MOST_WAIT } from '@nightworksio/lunarlight-backoff';
import { counted } from '@nightworksio/lunarlight-bytes';
import {
    HttpError,
    type HttpResponse,
    type Unanswered,
    rateLimitWait,
    rateLimited,
    retryAfterOf,
} from '@nightworksio/lunarlight-http';

import type { Hint } from './hint.ts';

/** The nanoseconds in a millisecond, as the http package counts a wait. */
const NANOS = 1_000_000n;

/**
 * What one sending came to, as a {@link Retry} reads it: the answer, or how nothing answered, where
 * a caller has the kind and no `HttpError` to hand.
 */
export type Heard = HttpResponse | Unanswered;

/** What one sending came to, as a sender hands it back: the answer, or the error nothing answered with. */
export type Answer = HttpResponse | HttpError;

/**
 * How long to wait before a request is sent again, as a {@link Decision} answers it, in
 * milliseconds: a wait the answer named, with a fraction where it named one, or one the sender
 * chose, in whole milliseconds and never longer than its `longest`.
 *
 * The two are told apart because only a wait the sender chose is moved where a {@link Retrying} is
 * jittered: a service that names a wait is waited for as long as it names, and one that leaves it to
 * the sender is asked again by its clients at times spread apart.
 */
export type Wait =
    | { readonly kind: 'named'; readonly after: number }
    | { readonly kind: 'chosen'; readonly after: number; readonly longest: number };

/**
 * What decides whether a request that failed is sent again, and how long it waits first: a
 * {@link Retry}, or a rule of the caller's own.
 *
 * It is asked after each sending of a request that repeats, and of no other, which is sent once;
 * the deadline is held and the jitter moves the wait it answers as they do a `Retry`'s. It sees what
 * a `Retry` sees: how many times the request was sent, what the last sending came to and the hints
 * the {@link Retrying} reads a body with. An answer whose body was longer than the request reads has
 * none, so a rule that will not ask again of such an answer can say so, where a `Retry` asks again
 * of a `503` whatever its body.
 */
export interface Decision {
    /**
     * How long to wait before sending again a request whose sending numbered `sent`, the first being
     * 0, came to `answer`, a wait its body names read through `hints`; nothing where it is not sent
     * again.
     */
    decide(sent: number, answer: Answer, hints: readonly Hint[]): Wait | undefined;
}

/** What makes a {@link Retry}: each setting, the standard one's where it is left out. */
export interface Settings {
    /** How many times a request is sent in all, the first included. Neither 0 nor 1 sends it again. */
    readonly attempts?: number;
    /** The wait before it is sent the second time, in milliseconds, doubled before each time after. */
    readonly wait?: number;
    /**
     * The longest wait taken, in milliseconds. A doubled wait is held to it, and an answer that asks
     * for a longer one is not sent again.
     */
    readonly longest?: number;
    /** Whether a request that timed out is sent again, after the doubling wait. */
    readonly timedOut?: boolean;
    /**
     * Whether a refusal for the rate limit that names no wait in its `Retry-After` or through a hint
     * is waited for until the limit resets, as its rate-limit fields say.
     */
    readonly reset?: boolean;
}

/** The most attempts a `Retry` counts, as the Rust crate's `u32` holds them. */
const MOST_ATTEMPTS = 0xff_ff_ff_ff;

/** `wait`, where it is whole milliseconds a wait holds; a `RangeError` naming `what` where not. */
function whole(wait: number, what: string): number {
    if (!Number.isInteger(wait) || wait < 0 || wait > MOST_WAIT) {
        throw new RangeError(`${what} is a whole number of milliseconds of a wait, not ${wait}`);
    }
    return wait;
}

/**
 * How a request that may be repeated is sent again where it failed in a way that may pass: how many
 * attempts in all, and how long it waits before each after the first.
 *
 * What may pass is a failure of the server's own other than `501`, no connection, and a connection
 * that broke off: a service still starting, a host restarting, a moment of load. A host that took
 * the connection and did not answer in time is not asked again, unless {@link Retry.timedOut} says
 * so: asking costs the whole wait again, and a host too slow once is slow the next time too. A rate
 * limit passes too, once it resets: a `429`, a `403` that some services answer for the same, or any
 * answer whose body a {@link Hint.rateLimited} reads as one, where the answer says when to ask
 * again. A `429` or `403` that does not say is not asked again, because asking blindly is what the
 * limit is there to stop. An answer whose body alone says it was refused for the rate limit, and
 * not for how long, is asked again as a failure of the server's own is, after the doubling wait the
 * sender chooses: the services that refuse that way name no reset, and backing off is how their
 * limit is waited out.
 *
 * A request that was not sent, because a policy or a budget refused it or no client sends it as it
 * is written, is not sent again: it is refused again however often it is asked.
 *
 * The wait doubles each time, from {@link Retry.wait}, so a service that is struggling is asked less
 * and less often. One that says how long to wait is waited for as long as it says, where that is no
 * longer than {@link Retry.longest}; one that asks for longer is not asked again, and its answer is
 * the answer. Where a refusal for the rate limit says when to ask again in its rate-limit fields
 * alone, by when the limit resets, that is the wait unless {@link Retry.reset} is off.
 */
export class Retry implements Decision {
    /**
     * Three attempts, the second after a second and the third after two, and a service's own wait
     * taken up to a minute.
     *
     * Two, because a blip has passed by the third try and an outage has not; a minute, because a
     * rate limit that resets within it is worth the wait for a run that is under way, and one that
     * resets later is the run's to plan around. A request that timed out is not sent again, and a
     * rate limit's reset is waited for.
     */
    static readonly STANDARD: Retry = new Retry();
    /** Nothing sent again: one attempt. */
    static readonly NEVER: Retry = new Retry({ attempts: 1 });

    /**
     * How many times a request is sent in all, the first included, as the problem package's `Retry`
     * counts its attempts. Neither 0 nor 1 sends it again.
     */
    readonly attempts: number;
    /** The wait before it is sent the second time, in milliseconds, doubled before each time after. */
    readonly wait: number;
    /**
     * The longest wait taken, in milliseconds. A doubled wait is held to it, and an answer that asks
     * for a longer one is not sent again.
     */
    readonly longest: number;
    /**
     * Whether a request that timed out is sent again, after the doubling wait, as one that never
     * connected is.
     *
     * Off unless asked for, for two reasons. The host took the request and may have acted on it
     * before its answer was given up, so even a request that repeats is sent twice only where doing
     * it twice is harmless. And each try costs the whole wait again, so three tries of a host that
     * hangs take three times as long to fail. A caller whose time-outs are short beside its waits,
     * and whose service is known to drop a request now and then, turns it on.
     */
    readonly timedOut: boolean;
    /**
     * Whether a refusal for the rate limit that names no wait in its `Retry-After` or through a
     * {@link Hint} is waited for until the limit resets, as its rate-limit fields
     * (`RateLimit-Reset`, `X-RateLimit-Reset-After`, `X-RateLimit-Reset`) say.
     *
     * On unless turned off. Off, only `Retry-After` and the hints name a wait, and a refusal that
     * names neither is one that names none: a `429` is not sent again, and a refusal in the body is
     * backed off. It is for a service whose reset fields say when a window ends for every caller
     * rather than when this one may ask again, and for a caller that waits only where it is told to.
     */
    readonly reset: boolean;

    /**
     * A retry of `settings`, the standard one's where one is left out.
     *
     * @throws {RangeError} where the attempts are not a count Rust's `u32` holds, or a wait is not
     *     whole milliseconds of no more than 2^53 − 1
     */
    constructor({
        attempts = 3,
        wait = 1000,
        longest = 60_000,
        timedOut = false,
        reset = true,
    }: Settings = {}) {
        if (counted(attempts, 'the attempts') > MOST_ATTEMPTS) {
            throw new RangeError(
                `the attempts are a count of no more than 4294967295, not ${attempts}`,
            );
        }
        this.attempts = attempts;
        this.wait = whole(wait, 'the first wait');
        this.longest = whole(longest, 'the longest wait');
        this.timedOut = timedOut;
        this.reset = reset;
    }

    /**
     * How long to wait before sending again a request whose sending numbered `sent`, the first being
     * 0, came to `answer`, reading a wait its body names through `hints`, in milliseconds. Nothing
     * where it is not sent again: it succeeded or failed in a way that does not pass, it was sent as
     * many times as these settings allow, or it asks for a longer wait than {@link Retry.longest}.
     *
     * The wait the answer asks for is the first of the hints that reads one, then its
     * `Retry-After`, then, where it refuses for the rate limit and {@link Retry.reset} is on, when
     * that resets.
     */
    again(sent: number, answer: Answer, hints: readonly Hint[] = []): number | undefined {
        return this.decide(sent, answer, hints)?.after;
    }

    /**
     * The wait {@link Retry.again} answers, for a sending that `heard` says what it came to: for a
     * caller whose client hands it a status and headers, or how nothing answered, and no
     * `HttpError`. It is the one decision `again` makes, over the same answer.
     */
    againHeard(sent: number, heard: Heard, hints: readonly Hint[] = []): number | undefined {
        return this.#decided(sent, heard, hints)?.after;
    }

    /** The one decision {@link Retry.again} makes, with whether the answer named the wait or the sender chose it. */
    decide(sent: number, answer: Answer, hints: readonly Hint[]): Wait | undefined {
        return this.#decided(sent, answer instanceof HttpError ? answer.kind : answer, hints);
    }

    /** The wait for the sending numbered `sent`, which `heard` says what it came to. */
    #decided(sent: number, heard: Heard, hints: readonly Hint[]): Wait | undefined {
        // The sending numbered `sent` is attempt `sent + 1`.
        if (counted(sent, 'the sendings') + 1 >= this.attempts) {
            return undefined;
        }
        const asked =
            typeof heard === 'string'
                ? unanswered(heard, this.timedOut)
                : this.#asked(heard, hints);
        if (asked === 'unsaid') {
            return { kind: 'chosen', after: this.#backedOff(sent), longest: this.longest };
        }
        return asked === 'not' || asked > BigInt(this.longest) * NANOS
            ? undefined
            : { kind: 'named', after: Number(asked) / Number(NANOS) };
    }

    /**
     * What `response` asks of a retry, reading a wait its body names through `hints`, and when its
     * rate limit resets where {@link Retry.reset} says to.
     *
     * A rate limit names its wait, as the first of the hints that reads one, its `Retry-After`, or,
     * where it reads the reset, when the limit resets: a `429` that names none is not asked again. A
     * `403` is a refusal for the rate limit where the http package reads it as one, naming a wait or
     * no requests left, or where a hint names a wait: one that does none of these refuses the
     * credential, which no wait cures. A failure of the server's own, and an answer of any status
     * that a hint reads as refused for the rate limit, may name its wait, and is otherwise sent again
     * after a wait the sender chooses.
     */
    #asked(response: HttpResponse, hints: readonly Hint[]): Asked {
        const hinted = hintedWait(response, hints);
        const limited = hinted ?? (this.reset ? rateLimitWait(response) : retryAfterOf(response));
        if (hints.some((hint) => hint.limits(response))) {
            return limited ?? 'unsaid';
        }
        if (rateLimited(response)) {
            return limited ?? 'not';
        }
        if (response.status === 403) {
            return hinted ?? 'not';
        }
        if (failing(response.status)) {
            return hinted ?? retryAfterOf(response) ?? 'unsaid';
        }
        return 'not';
    }

    /**
     * The wait before the sending after the one numbered `sent`: {@link Retry.wait}, doubled `sent`
     * times, and never longer than {@link Retry.longest}, a first wait longer than it included.
     * Jitter is the caller's to add, through {@link Retrying.jittered}, and moves the wait either way
     * rather than below it alone.
     */
    #backedOff(sent: number): number {
        return new Backoff(Math.min(this.wait, this.longest), this.longest, false).wait(sent);
    }
}

/**
 * What an answer asks of what would send its request again: to be sent after this many
 * nanoseconds, after a wait it leaves to the sender, or not at all.
 */
type Asked = bigint | 'unsaid' | 'not';

/** The wait the first of `hints` that reads one reads in `response`'s body, in nanoseconds. */
export function hintedWait(response: HttpResponse, hints: readonly Hint[]): bigint | undefined {
    for (const hint of hints) {
        const read = hint.read(response);
        if (read !== undefined) {
            return read;
        }
    }
    return undefined;
}

/**
 * What a request that went `unanswered` asks: one that found no connection or broke off is sent
 * again; one that timed out would cost the whole wait again and may have been acted on, so it is
 * sent again only where `timedOut` says so; and a refusal, or a request no client sends as it is
 * written, is refused again however often it is asked.
 */
function unanswered(unanswered: Unanswered, timedOut: boolean): Asked {
    switch (unanswered) {
        case 'unconnected':
        case 'broken':
            return 'unsaid';
        case 'timed_out':
            return timedOut ? 'unsaid' : 'not';
        default:
            return 'not';
    }
}

/**
 * Whether `status` is a failure of the server's own that may pass: any of the 500s but `501`, which
 * says the server does not do what was asked.
 */
export function failing(status: number): boolean {
    return status >= 500 && status < 600 && status !== 501;
}
