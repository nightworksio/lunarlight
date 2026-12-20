/**
 * How fast requests may go: {@link Rate.burst} at once, and one more each {@link Rate.every}
 * milliseconds.
 *
 * A bucket and not a fixed gap between requests, because a caller that has been quiet for a while
 * has used none of its share, and may spend a little of it at once without asking more over time
 * than one request each interval.
 */
export declare class Rate {
    /** No pace at all. */
    static readonly UNPACED: Rate;
    /** How long the bucket takes to gain one request back, in milliseconds. None paces nothing. */
    readonly every: number;
    /**
     * How many requests the bucket holds when it is full. A burst of none is taken as one: a bucket
     * that holds nothing would let nothing through.
     */
    readonly burst: number;
    /** One request each `every` milliseconds, `burst` at once, one where it is left out. */
    constructor(every: number, burst?: number);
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
export declare class UnreadableBucket extends Error {
    /** The kind of the error, in snake_case: the name it has in every language. */
    readonly kind = "unreadable";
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
export declare class Bucket {
    #private;
    /** A bucket that has let nothing through: full. */
    static readonly FULL: Bucket;
    private constructor();
    /**
     * The bucket a store kept as `kept`: the JSON object it was written as, parsed. An
     * {@link UnreadableBucket} where it is not one.
     */
    static from(kept: unknown): Bucket;
    /** The bucket as a store keeps it, which `JSON.stringify` writes. */
    toJSON(): KeptBucket;
    /** When it is full again, in milliseconds since 1970, where it is not full before then. */
    get fullAt(): number;
    /**
     * Takes `cost` requests from it at `now`, as `rate` says, where it holds them, with the bucket
     * after it. A bucket that does not hold them is left as it was. A cost of more than it holds
     * full never goes; a rate that paces nothing lets everything through and changes nothing.
     */
    take(rate: Rate, now: number, cost?: number): Taken;
    /** What {@link Bucket.take} would answer at `now`, with the bucket as it is. */
    peek(rate: Rate, now: number, cost?: number): Taken;
    /**
     * The bucket with `cost` requests given back, as `rate` counts them: requests it let through
     * that were never served, because a limit after it refused them. Never fuller than full.
     */
    giveBack(rate: Rate, cost: number): Bucket;
}
