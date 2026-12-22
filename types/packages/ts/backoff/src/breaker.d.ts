import { Backoff } from './backoff.ts';
/**
 * The latest instant a breaker holds, in milliseconds since 1970: 2^53 − 1, some 285,000 years, the
 * most a number holds exactly, so that every language keeps the same breaker.
 */
export declare const MOST_INSTANT: number;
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
export declare class Target {
    #private;
    private constructor();
    /** The target `name` stands for. */
    static of(name: string): Target;
    /** The target whose hash is `hash`, as a breaker kept elsewhere holds it. */
    static hashed(hash: number): Target;
    /** Its hash. */
    get(): number;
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
export declare class Trip {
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
    static readonly STANDARD: Trip;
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
    constructor(failures: number, pause: Backoff, trial: number);
    /** The longest pause, in milliseconds: the pause's longest, or its first where that is longer. */
    longest(): number;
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
export type Outcome = {
    readonly kind: 'answered';
} | {
    readonly kind: 'failed';
    readonly target?: Target | undefined;
} | {
    readonly kind: 'throttled';
    readonly after?: number | undefined;
} | {
    readonly kind: 'untold';
};
/** A kept breaker that is not one. Its kind is `unreadable` in every language. */
export declare class UnreadableBreaker extends Error {
    /** The kind of the error, in snake_case: the name it has in every language. */
    readonly kind = "unreadable";
}
/** A breaker as it is kept: every instant a number of milliseconds since 1970, and what is not there `null`. */
export interface Kept {
    readonly failures: number;
    readonly trips: number;
    readonly open_until_ms: number | null;
    readonly trial_until_ms: number | null;
    readonly target: number | null;
}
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
 *   longest pause, or for the next pause where it named no wait.
 * - A failure that comes in while it is open, from a request let through before it opened, is
 *   passed over; a late refusal for a rate limit still extends the pause.
 * - A request that was never sent says nothing of the service, and gives back the trial it held.
 */
export declare class Breaker {
    #private;
    /** A breaker that has seen nothing: closed. */
    static readonly CLOSED: Breaker;
    private constructor();
    /**
     * The breaker a store kept as `kept`: the JSON object it was written as, parsed. The three keys
     * that may be `null` may also be left out. An {@link UnreadableBreaker} where it is not one.
     */
    static from(kept: unknown): Breaker;
    /** The breaker as a store keeps it, which `JSON.stringify` writes. */
    toJSON(): Kept;
    /**
     * Whether a request may go at `now`, as `trip` says, with the breaker after it: where the
     * request is the trial of a half-open breaker, the breaker held for it.
     */
    admit(trip: Trip, now: number): Admission;
    /**
     * The breaker after the request `admitted` let through came to `outcome` at `now`, as `trip`
     * says. `drawn` moves the pause where it opens and the trip's pause is jittered, as
     * {@link Backoff.wait} takes it. An admission that refused the request changes nothing: that
     * request was never sent.
     */
    settle(trip: Trip, admitted: Admission, outcome: Outcome, now: number, drawn?: number): Breaker;
    /** How many failures were counted in a row. */
    get failures(): number;
    /** How many times it opened in a row, with no success in between. */
    get trips(): number;
    /** When its pause ends, in milliseconds since 1970, where it opened. Past it, it is half-open. */
    get openUntil(): number | undefined;
    /** When the trial that holds it stops holding it, where one was let through. */
    get trialUntil(): number | undefined;
    /** What the last counted failure was about, where it was about anything. */
    get target(): Target | undefined;
}
/**
 * `now`, a whole number of milliseconds since 1970, held to the instants a breaker and a bucket
 * hold: one before 1970 is 1970.
 */
export declare function instant(now: number): number;
