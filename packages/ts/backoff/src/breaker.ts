// A circuit breaker: a plain value a store can hold, which stops asking a service that keeps
// failing, worked out as the Rust crate does.

import { first, utf8 } from '@nightworksio/lunarlight-shared';

import { Backoff, MOST_FAILURES, checked, checkedDraw } from './backoff.ts';

/**
 * The latest instant a breaker holds, in milliseconds since 1970: 2^53 − 1, some 285,000 years, the
 * most a number holds exactly, so that every language keeps the same breaker.
 */
export const MOST_INSTANT: number = Number.MAX_SAFE_INTEGER;

/** The most a hash of a target is: what 32 bits hold. */
const MOST_HASH = 0xff_ff_ff_ff;

/**
 * What a failure was about, such as the site a request asked a service about, kept as the 32-bit
 * FNV-1a hash of its UTF-8.
 *
 * One site that makes a service fail says something about that site, not about the service, so a
 * {@link Breaker} counts a failure about the target it counted last once. A breaker is kept in a
 * store, often one that other processes read too, so it holds the hash and not the text: it is the
 * same size for every target, and it never holds a host, an address or anything else the caller
 * named. The hash is the same in every language:
 *
 * ```text
 * hash = 2,166,136,261
 * for each byte of the UTF-8: hash = (hash XOR byte) × 16,777,619, kept to 32 bits
 * ```
 */
export class Target {
    readonly #hash: number;

    private constructor(hash: number) {
        this.#hash = hash;
    }

    /** The target `name` stands for. */
    static of(name: string): Target {
        let hash = 0x81_1c_9d_c5;
        for (const byte of utf8(name)) {
            hash = Math.imul(hash ^ byte, 0x01_00_01_93) >>> 0;
        }
        return new Target(hash);
    }

    /** The target whose hash is `hash`, as a breaker kept elsewhere holds it. */
    static hashed(hash: number): Target {
        if (!Number.isInteger(hash) || hash < 0 || hash > MOST_HASH) {
            throw new RangeError(`a target's hash is a number from 0 to 4294967295, not ${hash}`);
        }
        return new Target(hash);
    }

    /** Its hash. */
    get(): number {
        return this.#hash;
    }
}

/**
 * When a {@link Breaker} opens and how long it stays open: what a breaker is held to, written in
 * code, while the breaker itself is kept in a store.
 *
 * It opens after {@link Trip.failures} failures in a row, each about a target other than the one
 * before, and pauses for the {@link Trip.pause}'s waits: the first after it opens, doubled each time
 * it opens again without a success in between. Once a pause is over one request at a time is let
 * through as a trial, which holds the breaker for at most {@link Trip.trial} milliseconds.
 */
export class Trip {
    /**
     * Five failures in a row, a pause of half a minute doubling to half an hour, jittered, and a
     * minute for a trial.
     *
     * Five, because a service that fails five different requests in a row is down rather than
     * unlucky; half a minute, because a restart is over by then; half an hour, because a service
     * down longer is the caller's to look into rather than to keep asking; jittered, because
     * processes that each keep a breaker of their own opened theirs at the same moment; and a
     * minute, longer than a request is let take.
     */
    static readonly STANDARD: Trip = new Trip(5, new Backoff(30_000, 1_800_000, true), 60_000);

    /** How many failures in a row open the breaker. None is taken as one. */
    readonly failures: number;
    /**
     * How long it stays open: the first wait after it opens, the next after it opens again, and so
     * on. Where it is jittered, each pause is moved by the draw the breaker is given.
     */
    readonly pause: Backoff;
    /**
     * How long a trial holds a half-open breaker before another request may go as the trial, in
     * milliseconds. A trial whose answer never comes, because its process ended or its outcome was
     * never kept, holds it no longer. None is taken as a millisecond.
     */
    readonly trial: number;

    /** A `RangeError` where `failures` or `trial` is not a whole number Rust's types hold. */
    constructor(failures: number, pause: Backoff, trial: number) {
        if (!Number.isInteger(failures) || failures < 0 || failures > MOST_FAILURES) {
            throw new RangeError(
                `the failures that open a breaker are a count from 0 to 4294967295, not ${failures}`,
            );
        }
        this.failures = failures;
        this.pause = pause;
        this.trial = checked(trial, 'a trial');
    }

    /** The longest pause, in milliseconds: the pause's longest, or its first where that is longer. */
    longest(): number {
        return Math.max(this.pause.longest, this.pause.first);
    }
}

/** Which way an {@link Admission} went, by the name it has in every language. */
export type AdmissionKind = 'closed' | 'trial' | 'open' | 'trying';

/**
 * Whether a breaker lets a request go, and until when it does not, with the breaker as it is after
 * it was asked: a trial it let through holds it. The admission is handed back to
 * {@link Breaker.settle} with the request's outcome, which is how a late answer is told from the
 * trial's.
 */
export interface Admission {
    /** Which way it went. */
    readonly kind: AdmissionKind;
    /**
     * When a trial stops holding the breaker, where it let one through, and where it refused, when
     * to ask again: when the pause or the trial's hold ends, in milliseconds since 1970. Nothing
     * where the breaker is closed.
     */
    readonly until: number | undefined;
    /** Whether the request may go. */
    readonly admitted: boolean;
    /** The breaker after it was asked, to be kept. */
    readonly breaker: Breaker;
}

/**
 * What a request a breaker let through came to, as the breaker counts it. Which answers are which is
 * the caller's to say, who knows the service.
 *
 * - `answered`: the service answered, whatever it answered, short of a failure or a rate limit.
 * - `failed`: the service failed, about the `target` where there was one.
 * - `throttled`: the service refused it for its rate limit, naming a wait of `after` milliseconds
 *   where it did.
 * - `untold`: the request was never sent, or was given up before it was answered.
 */
export type Outcome =
    | { readonly kind: 'answered' }
    | { readonly kind: 'failed'; readonly target?: Target | undefined }
    | { readonly kind: 'throttled'; readonly after?: number | undefined }
    | { readonly kind: 'untold' };

/** A kept breaker that is not one. Its kind is `unreadable` in every language. */
export class UnreadableBreaker extends Error {
    /** The kind of the error, in snake_case: the name it has in every language. */
    readonly kind = 'unreadable';
}

/** A breaker as it is kept: every instant a number of milliseconds since 1970, and what is not there `null`. */
export interface Kept {
    readonly failures: number;
    readonly trips: number;
    readonly open_until_ms: number | null;
    readonly trial_until_ms: number | null;
    readonly target: number | null;
}

/** The keys of a kept breaker. */
const KEPT: ReadonlySet<string> = new Set([
    'failures',
    'trips',
    'open_until_ms',
    'trial_until_ms',
    'target',
]);

/**
 * Whether to ask a service that has been failing, and what its answers say of it: a circuit
 * breaker.
 *
 * A client that keeps asking a service that is down waits out a failure each time, and adds its
 * load to a service that is trying to come back. A breaker stops it: after {@link Trip.failures}
 * failures in a row it opens, and refuses every request for a pause, without asking. Once the pause
 * is over it is half-open: it lets one request through as a trial, and refuses the rest until that
 * is answered. A trial that is answered closes it; one that fails opens it for twice the pause, up
 * to the longest.
 *
 * It holds numbers and nothing else, so it is kept wherever the caller keeps state, and it is the
 * same JSON in every language, so a breaker one language wrote another reads. It reads no clock:
 * each call is handed the time, in milliseconds since 1970, held to 0 and {@link MOST_INSTANT}. It
 * never changes: {@link Breaker.admit} and {@link Breaker.settle} answer the breaker as it is after
 * them, and a breaker shared through a store is written back only where the store still holds what
 * was read.
 *
 * - Every answer that is not a failure or a rate limit closes it, a late one included.
 * - A failure about the {@link Target} the last counted failure was about is not counted again, and
 *   a trial that fails that way proves nothing: the next request is the trial.
 * - A refusal for a rate limit opens it at once, for as long as the service asked, held to the
 *   longest pause, or for the next pause where it named no wait. A wait it names of no time says to
 *   ask again at once, and leaves the breaker as it is, handing on the trial it was.
 * - A failure that comes in while it is open, from a request let through before it opened, is
 *   passed over. A late refusal for a rate limit extends the pause where the wait it names ends
 *   later, and says nothing more: requests that went together and are refused together open it once.
 * - A request that was never sent says nothing of the service, and gives back the trial it held.
 */
export class Breaker {
    /** A breaker that has seen nothing: closed. */
    static readonly CLOSED: Breaker = new Breaker(0, 0, undefined, undefined, undefined);

    readonly #failures: number;
    readonly #trips: number;
    readonly #openUntil: number | undefined;
    readonly #trialUntil: number | undefined;
    readonly #target: Target | undefined;

    private constructor(
        failures: number,
        trips: number,
        openUntil: number | undefined,
        trialUntil: number | undefined,
        target: Target | undefined,
    ) {
        this.#failures = failures;
        this.#trips = trips;
        this.#openUntil = openUntil;
        this.#trialUntil = trialUntil;
        this.#target = target;
    }

    /**
     * The breaker a store kept as `kept`: the JSON object it was written as, parsed. The three keys
     * that may be `null` may also be left out. An {@link UnreadableBreaker} where it is not one.
     */
    static from(kept: unknown): Breaker {
        if (typeof kept !== 'object' || kept === null || Array.isArray(kept)) {
            throw new UnreadableBreaker('a kept breaker is an object');
        }
        const fields = kept as Readonly<Record<string, unknown>>;
        const unknown = Object.keys(fields).filter((key) => !KEPT.has(key));
        if (unknown.length > 0) {
            throw new UnreadableBreaker(`a kept breaker holds no ${unknown.join(', ')}`);
        }
        const target = number(fields, 'target', MOST_HASH);
        return new Breaker(
            count(fields, 'failures'),
            count(fields, 'trips'),
            number(fields, 'open_until_ms', MOST_INSTANT),
            number(fields, 'trial_until_ms', MOST_INSTANT),
            target === undefined ? undefined : Target.hashed(target),
        );
    }

    /** The breaker as a store keeps it, which `JSON.stringify` writes. */
    toJSON(): Kept {
        return {
            failures: this.#failures,
            trips: this.#trips,
            open_until_ms: this.#openUntil ?? null,
            trial_until_ms: this.#trialUntil ?? null,
            target: this.#target?.get() ?? null,
        };
    }

    /**
     * Whether a request may go at `now`, as `trip` says, with the breaker after it: where the
     * request is the trial of a half-open breaker, the breaker held for it.
     */
    admit(trip: Trip, now: number): Admission {
        const at = instant(now);
        if (this.#openUntil === undefined) {
            return admission('closed', undefined, this);
        }
        if (at < this.#openUntil) {
            return admission('open', this.#openUntil, this);
        }
        if (this.#trialUntil !== undefined && at < this.#trialUntil) {
            return admission('trying', this.#trialUntil, this);
        }
        const until = Math.min(at + Math.max(trip.trial, 1), MOST_INSTANT);
        const held = new Breaker(this.#failures, this.#trips, this.#openUntil, until, this.#target);
        return admission('trial', until, held);
    }

    /**
     * The breaker after the request `admitted` let through came to `outcome` at `now`, as `trip`
     * says. `drawn` moves the pause where it opens and the trip's pause is jittered, as
     * {@link Backoff.wait} takes it. An admission that refused the request changes nothing: that
     * request was never sent.
     */
    settle(
        trip: Trip,
        admitted: Admission,
        outcome: Outcome,
        now: number,
        drawn?: number,
    ): Breaker {
        if (drawn !== undefined) {
            checkedDraw(drawn);
        }
        if (!admitted.admitted) {
            return this;
        }
        const at = instant(now);
        // The trial that holds it, whose hold was not taken over: each holds it until a later
        // instant.
        const trial = admitted.kind === 'trial' && this.#trialUntil === admitted.until;
        switch (outcome.kind) {
            case 'answered':
                return Breaker.CLOSED;
            case 'untold':
                return trial ? this.#givenBack() : this;
            case 'throttled':
                return this.#throttled(trip, outcome.after, trial, at, drawn);
            case 'failed':
                return this.#failed(trip, outcome.target, trial, at, drawn);
        }
    }

    /**
     * The breaker after a rate limit that names the wait `after`, where it names one: open for that
     * wait, or for the trip's own where it names none and the breaker was shut or on `trial`.
     */
    #throttled(
        trip: Trip,
        after: number | undefined,
        trial: boolean,
        at: number,
        drawn?: number,
    ): Breaker {
        const named =
            after === undefined ? undefined : checked(after, 'the wait a rate limit names');
        // A wait of no time asks for none: the service may be asked again at once, so nothing is
        // paused, and the trial it was is handed on.
        if (named === 0) {
            return trial ? this.#givenBack() : this;
        }
        const pause = named === undefined ? undefined : Math.min(named, trip.longest());
        if (trial || this.#openUntil === undefined) {
            return this.#opened(
                at,
                pause ?? trip.pause.wait(this.#trips, drawn),
                this.#failures,
                this.#target,
            );
        }
        return pause === undefined ? this : this.#extended(at, pause);
    }

    /** How many failures were counted in a row. */
    get failures(): number {
        return this.#failures;
    }

    /** How many times it opened in a row, with no success in between. */
    get trips(): number {
        return this.#trips;
    }

    /** When its pause ends, in milliseconds since 1970, where it opened. Past it, it is half-open. */
    get openUntil(): number | undefined {
        return this.#openUntil;
    }

    /** When the trial that holds it stops holding it, where one was let through. */
    get trialUntil(): number | undefined {
        return this.#trialUntil;
    }

    /** What the last counted failure was about, where it was about anything. */
    get target(): Target | undefined {
        return this.#target;
    }

    /** After a failure about `target`, which the trial came to where `trial` says so. */
    #failed(
        trip: Trip,
        target: Target | undefined,
        trial: boolean,
        at: number,
        drawn: number | undefined,
    ): Breaker {
        // A breaker that is open acts on what a late failure says already.
        if (this.#openUntil !== undefined && !trial) {
            return this;
        }
        if (target !== undefined && target.get() === this.#target?.get()) {
            return trial ? this.#givenBack() : this;
        }
        const failures = Math.min(this.#failures + 1, MOST_FAILURES);
        if (!trial && failures < Math.max(trip.failures, 1)) {
            return new Breaker(failures, this.#trips, this.#openUntil, this.#trialUntil, target);
        }
        return this.#opened(at, trip.pause.wait(this.#trips, drawn), failures, target);
    }

    /** The same breaker, the hold of its trial given back: the next request goes as the trial. */
    #givenBack(): Breaker {
        return new Breaker(this.#failures, this.#trips, this.#openUntil, undefined, this.#target);
    }

    /**
     * Opened for `pause` milliseconds from `at`, where it was closed or its trial came to this: a
     * trial that did holds it no longer, and a closed breaker holds none.
     */
    #opened(at: number, pause: number, failures: number, target: Target | undefined): Breaker {
        return new Breaker(
            failures,
            Math.min(this.#trips + 1, MOST_FAILURES),
            this.#until(at, pause),
            undefined,
            target,
        );
    }

    /**
     * The same breaker, open for `pause` milliseconds from `at` where that ends later than the pause
     * it is in. A trial that is out keeps holding it, so that no second goes while its answer may
     * still come.
     */
    #extended(at: number, pause: number): Breaker {
        return new Breaker(
            this.#failures,
            this.#trips,
            this.#until(at, pause),
            this.#trialUntil,
            this.#target,
        );
    }

    /**
     * When a pause of `pause` milliseconds from `at` ends, or the pause it is in where that ends
     * later: a pause is never cut short. The sum may pass what a number holds exactly, and is then
     * past the latest instant, which it is held to.
     */
    #until(at: number, pause: number): number {
        const until = Math.min(at + pause, MOST_INSTANT);
        return Math.max(this.#openUntil ?? until, until);
    }
}

/** An admission of `kind`, until `until`, with the breaker after it. */
function admission(kind: AdmissionKind, until: number | undefined, breaker: Breaker): Admission {
    return { kind, until, admitted: kind === 'closed' || kind === 'trial', breaker };
}

/**
 * `now`, a whole number of milliseconds since 1970, held to the instants a breaker and a bucket
 * hold: one before 1970 is 1970.
 */
export function instant(now: number): number {
    if (!Number.isInteger(now)) {
        throw new RangeError(`the time is a whole number of milliseconds since 1970, not ${now}`);
    }
    return Math.max(0, Math.min(now, MOST_INSTANT));
}

/** The count at `key` of a kept breaker, which it holds. */
function count(fields: Readonly<Record<string, unknown>>, key: string): number {
    const value = number(fields, key, MOST_FAILURES);
    if (value === undefined) {
        throw new UnreadableBreaker(`a kept breaker holds its ${key}`);
    }
    return value;
}

/** The number at `key` of a kept breaker, from 0 to `most`, or nothing where it is null or left out. */
function number(
    fields: Readonly<Record<string, unknown>>,
    key: string,
    most: number,
): number | undefined {
    const value = fields[key] ?? null;
    if (value === null) {
        return undefined;
    }
    if (typeof value !== 'number' || !Number.isInteger(value) || value < 0 || value > most) {
        throw new UnreadableBreaker(
            `a kept breaker's ${key} is a number from 0 to ${most}, not ${shown(value)}`,
        );
    }
    return value;
}

/** The most characters of a kept text a refusal quotes. */
const SHOWN = 32;

/**
 * How a kept value that is no count shows in a refusal: a number or a truth as it is written, a
 * text by its first {@link SHOWN} characters, and anything else by its type, so that no store's
 * value makes the message long, or throws as `JSON.stringify` throws at a `bigint`.
 */
function shown(value: unknown): string {
    if (typeof value === 'number' || typeof value === 'boolean') {
        return String(value);
    }
    if (typeof value === 'string') {
        const cut = first(value, SHOWN);
        return `${JSON.stringify(cut)}${cut.length < value.length ? '…' : ''}`;
    }
    return Array.isArray(value) ? 'array' : typeof value;
}
