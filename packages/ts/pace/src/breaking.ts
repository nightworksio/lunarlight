// A sender that stops asking a service that keeps failing.

import {
    type Admission,
    type Breaker,
    MOST_WAIT,
    type Outcome,
    type Target,
    type Trip,
} from '@nightworksio/lunarlight-backoff';
import { LATEST_TIMESTAMP_MILLIS, type Random, draw } from '@nightworksio/lunarlight-shared';
import type { Clock } from '@nightworksio/lunarlight-clock';
import {
    HttpError,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Sending,
    refusedBeforeSending,
    unsendable,
} from '@nightworksio/lunarlight-http';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import { type Said, type Says, type Sentence, messageOf } from '@nightworksio/lunarlight-said';

import type { Hint } from './hint.ts';
import { type Kept, KeptError, same } from './kept.ts';
import * as messages from './messages.ts';
import type { Answer } from './retry.ts';
import { heard } from './said.ts';
import { answerOf, handedBack } from './sent.ts';

/**
 * How many times a change to a breaker is tried where another process changed it first. A change
 * that keeps losing is to a breaker that many change at once, and the store is taken as unable to
 * keep it.
 */
export const MOST_TRIES = 8;

/** The nanoseconds in a millisecond, as the http package counts a wait. */
const NANOS = 1_000_000n;

/** What a sender that asks through a breaker is made of, which each of its changes copies. */
interface Parts {
    readonly send: Send;
    readonly clock: Clock;
    readonly kept: Kept;
    readonly trip: Trip;
    readonly hints: readonly Hint[];
    readonly reset: boolean;
    readonly targeting: ((request: HttpRequest) => Target | undefined) | undefined;
    readonly random: Random | undefined;
}

/**
 * Any sender, asking a service through a `Breaker`: after the `Trip`'s failures in a row it refuses
 * every request for a pause, without asking, and once a pause is over it lets one request at a time
 * through as a trial. Its {@link Breaking.send} is a sender itself.
 *
 * What an answer says of the service is {@link outcome}'s. A failure is counted against the `Target`
 * the request is about, where {@link Breaking.targeted} says which.
 *
 * A refused request is an `HttpError` of kind `refused` whose reason is a {@link Tripped}'s, which
 * says nothing of the request; {@link Breaking.admit} throws the `Tripped` itself, for a caller that
 * asks before it makes a request. A request whose headers cannot be written is refused as every
 * sender refuses it before the breaker is read, so it takes no trial.
 *
 * The breaker is read from a {@link Kept} before each request and written back after it, only where
 * the store still holds what was read, so isolates that share no memory share one breaker and let
 * one trial through between them. {@link Held} keeps one in memory, for one process. A store that
 * cannot be read or written refuses every request, as a `Tripped` of kind `unkept`: without the
 * breaker there is no telling whether the service may be asked, and a trial let through blind may
 * be the second. Where the store fails after a request went, the answer is the answer; a trial it
 * was is held no longer than the trip's lease. Anything a sender throws that is not an `HttpError`
 * tells nothing of the service, and gives a trial back.
 *
 * Put it inside a {@link Retrying}, so that each sending is let through or refused and counted, and
 * outside an {@link AtOnce} and a {@link Pace}, so that a refused request takes no place and spends
 * no budget. A request it refuses is not sent again.
 */
export class Breaking {
    #parts: Parts;

    /** `send`, asked through the breaker `kept` keeps, as `trip` says, reading the time from `clock`. */
    constructor(send: Send, clock: Clock, kept: Kept, trip: Trip) {
        this.#parts = {
            send,
            clock,
            kept,
            trip,
            hints: [],
            reset: true,
            targeting: undefined,
            random: undefined,
        };
    }

    /**
     * The same, reading a refusal for the rate limit, or the wait it names, from an answer's body
     * where `hint` says, after any hints it already reads.
     */
    hinted(hint: Hint): Breaking {
        return this.#with({ hints: [...this.#parts.hints, hint] });
    }

    /**
     * The same, reading when a refusal for the rate limit that names no wait in its `Retry-After` or
     * through a {@link Hint} resets from its rate-limit fields where `reset`, as it does unless told
     * otherwise, and pausing for no wait it names where not: as a {@link Retry}'s
     * {@link Retry.reset} says, which one inside it is given the same.
     */
    reset(reset: boolean): Breaking {
        return this.#with({ reset });
    }

    /**
     * The same, counting a failure against the target `target` reads from its request: the site a
     * request asks a service about, say. A failure about the target the last counted one was about is
     * not counted again, so one broken site does not pause a service. Without it, every failure is
     * counted.
     */
    targeted(target: (request: HttpRequest) => Target | undefined): Breaking {
        return this.#with({ targeting: target });
    }

    /**
     * The same, moving each pause by a draw of two bytes from `random`, where the trip's pause is
     * jittered. A draw the source cannot make, or no source, leaves the pause whole.
     */
    drawing(random: Random): Breaking {
        return this.#with({ random });
    }

    /**
     * Whether a request may go now, with the breaker kept holding it where it is the trial; the
     * admission is handed to {@link Breaking.settle} once the request is answered.
     *
     * @throws {Tripped} where the breaker is open, its trial is out, or the store cannot keep it
     */
    async admit(): Promise<Admission> {
        const { clock, trip } = this.#parts;
        const now = clock.now().getTime();
        const admission = await this.#change((breaker) => {
            const admitted = breaker.admit(trip, now);
            return [admitted, admitted.breaker];
        }).catch(unkept);
        if (!admission.admitted) {
            // A breaker that refuses always says until when.
            throw new Tripped(
                admission.kind === 'open' ? 'open' : 'trying',
                Number(admission.until),
            );
        }
        return admission;
    }

    /**
     * Keeps what the request `admission` let through came to.
     *
     * @throws {KeptError} where the store cannot keep it
     */
    async settle(admission: Admission, outcome: Outcome): Promise<void> {
        const { clock, trip, random } = this.#parts;
        const now = clock.now().getTime();
        const drawn = random === undefined ? undefined : draw(random);
        await this.#change((breaker) => [
            undefined,
            breaker.settle(trip, admission, outcome, now, drawn),
        ]);
    }

    /**
     * What `request` came to, sent with `sending` where the breaker lets it go.
     *
     * @throws {HttpError} of kind `refused` where the breaker refuses it, or where the request
     *     carries a secret bound to other hosts than its URL's; a `HeaderError` where a header
     *     cannot be written; the reason of the signal `sending` carries where it is aborted
     *     before the breaker is asked; and whatever the sender throws, as it came
     */
    readonly send: (request: HttpRequest, sending?: Sending) => Promise<HttpResponse> = async (
        request: HttpRequest,
        sending?: Sending,
    ): Promise<HttpResponse> => {
        const fault = unsendable(request);
        if (fault !== undefined) {
            throw fault;
        }
        sending?.signal?.throwIfAborted();
        const { send, hints, reset, targeting } = this.#parts;
        const target = targeting?.(request);
        const admission = await this.admit().catch((error: unknown) => {
            throw error instanceof Tripped
                ? new HttpError('refused', request.url, error.message)
                : error;
        });
        let answer: Answer;
        try {
            answer = await answerOf(send, request, sending);
        } catch (error) {
            await this.settle(admission, { kind: 'untold' }).catch(() => undefined);
            throw error;
        }
        const counted = outcome(answer, hints, reset);
        // The request went, and its answer is the answer: a breaker the store cannot keep refuses the
        // next request instead.
        await this.settle(
            admission,
            counted.kind === 'failed' ? { kind: 'failed', target } : counted,
        ).catch(() => undefined);
        return handedBack(answer);
    };

    /**
     * Reads the breaker, changes it as `change` says, and writes it back where it changed and the
     * store still holds what was read; reads it again where another changed it first.
     */
    async #change<T>(change: (breaker: Breaker) => readonly [T, Breaker]): Promise<T> {
        const { kept } = this.#parts;
        for (let tries = 0; tries < MOST_TRIES; tries++) {
            const read = await kept.read().catch(failed);
            const [answer, breaker] = change(read);
            if (same(breaker, read) || (await kept.swap(read, breaker).catch(failed))) {
                return answer;
            }
        }
        throw new KeptError(
            `the breaker was changed by another each of the ${MOST_TRIES} times it was read`,
        );
    }

    /** The same, with `changes`. */
    #with(changes: Partial<Parts>): Breaking {
        const { send, clock, kept, trip } = this.#parts;
        const made = new Breaking(send, clock, kept, trip);
        made.#parts = { ...this.#parts, ...changes };
        return made;
    }
}

/** Throws what a store rejected with as a {@link KeptError}, its words what it says of itself. */
function failed(error: unknown): never {
    throw error instanceof KeptError ? error : new KeptError(String(error));
}

/** Throws a store's {@link KeptError} as the {@link Tripped} it refuses a request for, and anything else as it came. */
function unkept(error: unknown): never {
    throw error instanceof KeptError ? Tripped.unkept(error) : error;
}

/**
 * What `answer` says of the service, as a `Breaker` counts it, reading a refusal for the rate limit
 * and the wait it names from its body through `hints`, and when its rate limit resets where `reset`
 * says to, as a {@link Retry} with the same `reset` reads it.
 *
 * - A failure of the server's own other than `501`, which says the server does not do what was
 *   asked, a `408`, and a request that timed out, found no connection or broke off are failures,
 *   about no target.
 * - A refusal for the rate limit is one: a `429`, a `403` that the http package reads as one or whose
 *   wait a hint reads, and any answer a hint reads as refused for it. It names the wait the first
 *   hint reads, or else its `Retry-After`, or, where `reset`, when its limit resets, in whole
 *   milliseconds, rounded down as a breaker counts them.
 * - A request that was not sent, which a policy or a budget refused, or which no client sends as it
 *   is written, says nothing.
 * - Every other answer, a `404` or a `400` among them, says the service answered.
 */
export function outcome(answer: Answer, hints: readonly Hint[] = [], reset = true): Outcome {
    if (answer instanceof HttpError) {
        return refusedBeforeSending(answer.kind) ? { kind: 'untold' } : { kind: 'failed' };
    }
    const said = heard(answer, hints, reset);
    switch (said.kind) {
        case 'limited':
            return {
                kind: 'throttled',
                after: said.wait === undefined ? undefined : millis(said.wait),
            };
        case 'failing':
            return { kind: 'failed' };
        default:
            return { kind: 'answered' };
    }
}

/** `nanos` in whole milliseconds, rounded down, and the most a wait holds where it is longer. */
function millis(nanos: bigint): number {
    return Math.min(Number(nanos / NANOS), MOST_WAIT);
}

/** Why a {@link Breaking} refused a request, by the name it has in every language. */
export type TrippedKind = 'open' | 'trying' | 'unkept';

/**
 * Why a {@link Breaking} refused a request: the breaker is open, its trial is out, or the store it is
 * kept in could not read or write it. It says nothing of the request, so it can be shown and logged
 * as it is.
 */
export class Tripped extends Error implements Explain, Says {
    override readonly name = 'Tripped';
    /** What it says, in no language. */
    readonly said: Said;
    /** Which it is, the same in every language. */
    readonly kind: TrippedKind;
    /** Where the breaker is open or half-open, when its pause or the trial's hold ends. */
    readonly until: Date | undefined;
    declare readonly cause: KeptError | undefined;

    /** @internal */
    constructor(kind: 'open' | 'trying', until: number);
    /** @internal */
    constructor(kind: 'unkept', error: KeptError);
    constructor(kind: TrippedKind, at: number | KeptError) {
        if (typeof at === 'number') {
            // A breaker holds instants past the latest a date holds, which is the time it is open to.
            const until = new Date(Math.min(at, LATEST_TIMESTAMP_MILLIS));
            const message =
                kind === 'open'
                    ? messages.breakerOpen(written(until))
                    : messages.breakerTrying(written(until));
            super(message.english);
            this.said = message.said;
            this.until = until;
        } else {
            const message = messages.breakerUnkept(messageOf(at));
            super(message.english, { cause: at });
            this.said = message.said;
            this.until = undefined;
        }
        this.kind = kind;
    }

    /** The refusal of a breaker whose store failed with `error`. */
    static unkept(error: KeptError): Tripped {
        return new Tripped('unkept', error);
    }

    /**
     * A breaker refused the request before it was sent, so nothing was changed there. An open one is
     * waited out; one whose store failed is the store's to mend, and until it is, no request goes
     * through it.
     */
    explain(code: Code): Problem {
        const [what, todo] = EXPLAINED[this.kind]();
        return Problem.saying(code, what, messages.explainedBreakerMeans(), todo).withDetail(
            messageOf(this),
        );
    }
}

/** What each kind of refusal is, and what to do about it. */
const EXPLAINED: Readonly<Record<TrippedKind, () => readonly [what: Sentence, todo: Sentence]>> = {
    open: () => [messages.explainedOpenWhat(), messages.explainedOpenTodo()],
    trying: () => [messages.explainedTryingWhat(), messages.explainedTryingTodo()],
    unkept: () => [messages.explainedUnkeptWhat(), messages.explainedUnkeptTodo()],
};

/**
 * `at` as RFC 3339 writes it in UTC, as the Rust crate's `jiff` writes a timestamp: a part of a
 * second only where there is one, in as few digits as it takes, which is how a number writes the
 * milliseconds as a part of a second. A breaker's instants are from 1970 to the year 9999, which
 * `toISOString` writes in four digits.
 */
function written(at: Date): string {
    return `${at.toISOString().slice(0, 19)}${String(at.getUTCMilliseconds() / 1000).slice(1)}Z`;
}
