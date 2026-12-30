// A token bucket: how fast requests may come, as a plain value a store can hold, worked out as the
// Rust crate does.

import { counted } from '@nightworksio/lunarlight-shared';

import { checked } from './backoff.ts';
import { MOST_INSTANT, instant } from './breaker.ts';

/** The most requests a bucket holds, or a cost asks for: what 32 bits hold, as in Rust. */
const MOST_COUNT = 0xff_ff_ff_ff;

/**
 * How fast requests may go: {@link Rate.burst} at once, and one more each {@link Rate.every}
 * milliseconds.
 *
 * A bucket and not a fixed gap between requests, because a caller that has been quiet for a while
 * has used none of its share, and may spend a little of it at once without asking more over time
 * than one request each interval.
 */
export class Rate {
    /** No pace at all. */
    static readonly UNPACED: Rate = new Rate(0);

    /** How long the bucket takes to gain one request back, in milliseconds. None paces nothing. */
    readonly every: number;
    /**
     * How many requests the bucket holds when it is full. A burst of none is taken as one: a bucket
     * that holds nothing would let nothing through.
     */
    readonly burst: number;

    /** One request each `every` milliseconds, `burst` at once, one where it is left out. */
    constructor(every: number, burst = 1) {
        this.every = checked(every, 'an interval');
        this.burst = counted(burst, 'a burst', MOST_COUNT);
    }
}

/**
 * What taking from a {@link Bucket} came to, with the bucket after it: the bucket as it was where
 * the cost was not let through, or was only asked about.
 */
export interface Taken {
    /** Whether the requests were let through. */
    readonly admitted: boolean;
    /** How many requests of a cost of one the bucket still holds after it. */
    readonly remaining: number;
    /**
     * How long until the bucket holds as many as were asked, in milliseconds: none where they were
     * let through, and `undefined` where it never will, because they are more than it holds full.
     */
    readonly wait: number | undefined;
    /** How long until the bucket is full again, in milliseconds, after what was let through. */
    readonly fullIn: number;
    /** The bucket after it, to be kept. */
    readonly bucket: Bucket;
}

/** A kept bucket that is not one. Its kind is `unreadable` in every language. */
export class UnreadableBucket extends Error {
    /** The kind of the error, in snake_case: the name it has in every language. */
    readonly kind = 'unreadable';
}

/** A bucket as it is kept: the instant it is full again, in milliseconds since 1970. */
export interface KeptBucket {
    readonly full_at_ms: number;
}

/**
 * A token bucket kept as one instant: when it is full again.
 *
 * A bucket that let a request through at `now` is full again `every` later, and one that let `n`
 * through at once `n` of `every` later; a request is let through while that instant is no more than
 * the bucket's worth of `every` ahead of the time it comes. So the whole bucket is that instant, in
 * whole milliseconds since 1970, which needs no refilling and is the same JSON in every language,
 * `{ "full_at_ms" }`, so processes that keep their buckets in one store share them. One that was
 * never written is full.
 *
 * It reads no clock: each call is handed the time, in milliseconds since 1970, held to 0 and
 * {@link MOST_INSTANT}. It never changes: {@link Bucket.take} answers the bucket as it is after it,
 * and a bucket shared through a store is written back only where the store still holds what was
 * read.
 */
export class Bucket {
    /** A bucket that has let nothing through: full. */
    static readonly FULL: Bucket = new Bucket(0);

    readonly #fullAt: number;

    private constructor(fullAt: number) {
        this.#fullAt = fullAt;
    }

    /**
     * The bucket a store kept as `kept`: the JSON object it was written as, parsed. An
     * {@link UnreadableBucket} where it is not one.
     */
    static from(kept: unknown): Bucket {
        if (typeof kept !== 'object' || kept === null || Array.isArray(kept)) {
            throw new UnreadableBucket('a kept bucket is an object');
        }
        const keys = Object.keys(kept);
        if (keys.length !== 1 || keys[0] !== 'full_at_ms') {
            throw new UnreadableBucket('a kept bucket holds full_at_ms and nothing else');
        }
        const fullAt: unknown = (kept as Readonly<Record<string, unknown>>)['full_at_ms'];
        if (!Number.isSafeInteger(fullAt) || (fullAt as number) < 0) {
            throw new UnreadableBucket(
                `full_at_ms is an instant from 0 to ${MOST_INSTANT}, not ${String(fullAt)}`,
            );
        }
        return new Bucket(fullAt as number);
    }

    /** The bucket as a store keeps it, which `JSON.stringify` writes. */
    toJSON(): KeptBucket {
        return { full_at_ms: this.#fullAt };
    }

    /** When it is full again, in milliseconds since 1970, where it is not full before then. */
    get fullAt(): number {
        return this.#fullAt;
    }

    /**
     * Takes `cost` requests from it at `now`, as `rate` says, where it holds them, with the bucket
     * after it. A bucket that does not hold them is left as it was. A cost of more than it holds
     * full never goes; a rate that paces nothing lets everything through and changes nothing.
     */
    take(rate: Rate, now: number, cost = 1): Taken {
        return this.#taking(rate, now, cost, true);
    }

    /** What {@link Bucket.take} would answer at `now`, with the bucket as it is. */
    peek(rate: Rate, now: number, cost = 1): Taken {
        return this.#taking(rate, now, cost, false);
    }

    /**
     * Takes the next turn from it at `now`, as `rate` says, whether it holds a request or not: how
     * long the request waits for that turn, in milliseconds, none where the bucket held one, and the
     * bucket after it. It never refuses, so a sender that sends every request it is handed, each at
     * its turn, as a pace does, takes them this way, in the order they came. A rate that paces
     * nothing waits none and changes nothing.
     */
    turn(rate: Rate, now: number): readonly [wait: number, bucket: Bucket] {
        const moment = instant(now);
        if (rate.every === 0) {
            return [0, this];
        }
        // Worked out in whole numbers past what a number holds exactly, as Rust's 64 bits are.
        const every = BigInt(rate.every);
        const whole = every * BigInt(Math.max(rate.burst, 1));
        const reach = BigInt(Math.max(this.#fullAt, moment)) + every;
        const next = BigInt(Math.min(Number(reach), MOST_INSTANT));
        const wait = next - BigInt(moment) - whole;
        return [wait > 0n ? Number(wait) : 0, new Bucket(Number(next))];
    }

    /**
     * The bucket with `cost` requests given back, as `rate` counts them: requests it let through
     * that were never served, because a limit after it refused them. Never fuller than full.
     */
    giveBack(rate: Rate, cost: number): Bucket {
        const back = BigInt(rate.every) * BigInt(counted(cost, 'a cost', MOST_COUNT));
        const at = BigInt(this.#fullAt) - back;
        // A sum past what a number holds exactly is still below nothing, which it is held to.
        return new Bucket(Math.max(Number(at), 0));
    }

    /** What taking `cost` at `now` comes to, the bucket kept where `taking` and it goes. */
    #taking(rate: Rate, now: number, cost: number, taking: boolean): Taken {
        counted(cost, 'a cost', MOST_COUNT);
        const held = BigInt(Math.max(rate.burst, 1));
        const moment = instant(now);
        const at = BigInt(moment);
        if (rate.every === 0) {
            return { admitted: true, remaining: Number(held), wait: 0, fullIn: 0, bucket: this };
        }
        // Worked out in whole numbers past what a number holds exactly, as Rust's 64 bits are.
        const every = BigInt(rate.every);
        const whole = every * held;
        const start = BigInt(Math.max(this.#fullAt, moment));
        // A reach past what a number holds exactly is still past the latest instant, which it is
        // held to.
        const reach = start + every * BigInt(cost);
        const next = BigInt(Math.min(Number(reach), MOST_INSTANT));
        const ahead = next - at;
        const fits = BigInt(cost) <= held;
        if (fits && ahead <= whole) {
            const bucket = taking ? new Bucket(Number(next)) : this;
            const remaining = requests(whole - ahead, every);
            return { admitted: true, remaining, wait: 0, fullIn: Number(ahead), bucket };
        }
        const behind = start - at;
        return {
            admitted: false,
            remaining: Math.max(requests(whole - behind, every), 0),
            wait: fits ? Number(ahead - whole) : undefined,
            fullIn: Number(behind),
            bucket: this,
        };
    }
}

/**
 * How many whole requests `ms` of a bucket hold, at one each `every` milliseconds: never more than
 * the bucket holds, so never more than 32 bits, and none or fewer where `ms` is below nothing.
 */
function requests(ms: bigint, every: bigint): number {
    return Number(ms / every);
}
