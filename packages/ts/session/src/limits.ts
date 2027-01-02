// How long a session is kept: unused, and at all.

import { secondInDate, secondsOf } from '@nightworksio/lunarlight-shared';

import { handed, stood } from './wasm.ts';

/** How long a session is kept unused unless the caller says, in seconds: two hours. */
export const IDLE = 7_200;

/** How long a session is kept from its sign-in, however much it is used, in seconds: a day. */
export const ABSOLUTE = 86_400;

/**
 * How often, at most, a session's last use is written, in seconds: every request that writes it is
 * a write to the store, and a minute's error is nothing to an idle time of hours. A session kept
 * idle for less is written at half its idle time.
 */
export const TOUCH = 60;

/** Where a session stands when a request carries it. */
export type Standing = 'live' | 'touch' | 'idle' | 'expired';

/** Whether a session that stands so holds, written again or not. */
export function holds(standing: Standing): boolean {
    return standing === 'live' || standing === 'touch';
}

/** A count of whole seconds, from a lifetime the caller set. */
function whole(seconds: number, what: string): number {
    if (!Number.isSafeInteger(seconds)) {
        throw new RangeError(`${what} is no whole number of seconds`);
    }
    return seconds;
}

/**
 * The whole second `at` is in, counted from 1970 and rounded down, as the crate's caller counts one:
 * a `RangeError` where no timestamp of the crate holds it, an Invalid Date among them.
 */
function second(at: Date, what: string): bigint {
    if (secondsOf(at) === undefined) {
        throw new RangeError(`${what} is no instant`);
    }
    return BigInt(secondInDate(at));
}

/**
 * The seconds from `now` to `created` and `absolute`, none where that is past.
 *
 * Each sum of seconds is worked out whole, as a `bigint`, so one past 2^53 is exact, as the crate's
 * `i64` sums are; none reaches the bounds the crate saturates at, since each lifetime here is a safe
 * integer. Only the answer is rounded, to the number nearest it.
 */
function kept(created: bigint, absolute: number, now: bigint): number {
    const left = created + BigInt(absolute) - now;
    return Math.max(Number(left), 0);
}

/**
 * How long a session is kept unused, and how long from its sign-in, each in whole seconds. A
 * session is ended once it is older than its absolute lifetime, and before that once it is left
 * unused for its idle time: both are asked of every request that carries it, by
 * {@link Limits.standing}.
 */
export class Limits {
    readonly #idle: number;
    readonly #absolute: number;

    private constructor(idle: number, absolute: number) {
        this.#idle = idle;
        this.#absolute = absolute;
    }

    /** Sessions kept {@link IDLE} unused and {@link ABSOLUTE} at most. */
    static of(): Limits {
        return new Limits(IDLE, ABSOLUTE);
    }

    /** The same, a session kept `idle` seconds unused. */
    idle(idle: number): Limits {
        if (whole(idle, 'an idle time') < 0) {
            throw new RangeError('an idle time is no shorter than none');
        }
        return new Limits(idle, this.#absolute);
    }

    /** The same, a session kept `absolute` seconds at most from its sign-in. */
    absolute(absolute: number): Limits {
        if (whole(absolute, 'a lifetime') < 0) {
            throw new RangeError('a lifetime is no shorter than none');
        }
        return new Limits(this.#idle, absolute);
    }

    /** How long a session is kept unused, in seconds. */
    mostIdle(): number {
        return this.#idle;
    }

    /** How long a session is kept from its sign-in, in seconds. */
    mostAbsolute(): number {
        return this.#absolute;
    }

    /**
     * Where a session signed in to at `created` and last written as used at `seen` stands at `now`,
     * each read to its whole second: `expired` from its sign-in and its absolute
     * lifetime on, which is asked first, so a session used all along still ends; `idle` from its
     * last use and its idle time on; and live otherwise, `touch` where its last use was written
     * {@link TOUCH} ago or more, or half its idle time where that is less, and is written again now.
     *
     * @throws RangeError where one of the three is no time the Rust crate's timestamps hold.
     */
    standing(created: Date, seen: Date, now: Date): Standing {
        const begun = second(created, 'a sign-in');
        const used = second(seen, 'a last use');
        const at = second(now, 'the time');
        const asked = handed();
        if (asked !== undefined) {
            return stood(asked, { ...this.#asked(), created, seen, now }).standing;
        }
        if (at >= begun + BigInt(this.#absolute)) {
            return 'expired';
        }
        if (at >= used + BigInt(this.#idle)) {
            return 'idle';
        }
        return at - used >= BigInt(this.#touch()) ? 'touch' : 'live';
    }

    /**
     * How many seconds a session signed in to at `created` is kept from `now`, each read to its whole
     * second, at most: what its cookie's `Max-Age` says, none where it has expired. An answer past
     * `Number.MAX_SAFE_INTEGER` is the number nearest the exact one, as JSON reads the crate's.
     *
     * @throws RangeError where either is no time the Rust crate's timestamps hold.
     */
    left(created: Date, now: Date): number {
        const begun = second(created, 'a sign-in');
        const at = second(now, 'the time');
        const asked = handed();
        if (asked !== undefined) {
            return stood(asked, { ...this.#asked(), created, seen: created, now }).left;
        }
        return kept(begun, this.#absolute, at);
    }

    /** The limits, as the module reads them. */
    #asked(): { readonly idle: number; readonly absolute: number } {
        return { idle: this.#idle, absolute: this.#absolute };
    }

    /** How long a session goes unused before its use is written again. */
    #touch(): number {
        return Math.min(TOUCH, Math.floor(this.#idle / 2));
    }
}
