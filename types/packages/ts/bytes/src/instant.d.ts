/** The last instant a timestamp holds: the last nanosecond of {@link LATEST_TIMESTAMP}. */
export declare const LATEST_INSTANT: bigint;
/**
 * The instant `at` is, to the millisecond it holds.
 *
 * @throws {RangeError} where `at` is an Invalid Date, which is no instant
 */
export declare function epochNanos(at: Date): bigint;
/** The instant the whole second `second` since 1970 starts at. */
export declare function nanosAt(second: number): bigint;
/**
 * The whole seconds of `at`, its part of a second dropped toward 1970, as `jiff`'s `as_second`
 * drops it: half a second before 1970 is in its second 0.
 */
export declare function asSecond(at: bigint): number;
/**
 * The whole second `at` is in, counted from 1970 and rounded down, as a time written in whole
 * seconds counts it and the Rust crates' clock names it: half a second before 1970 is in the second
 * before it, -1.
 */
export declare function secondIn(at: bigint): number;
/**
 * The whole second `date` is in, counted as {@link secondIn} counts an instant's: rounded down, so
 * half a second before 1970 is in the second before it. A date that holds no time is in no second,
 * and is `NaN`, which every bound a caller holds a second to refuses.
 */
export declare function secondInDate(date: Date): number;
/** The nanoseconds of `at` past {@link secondIn}'s second, from 0 to 999 999 999. */
export declare function nanosPast(at: bigint): number;
/** The last whole second before `at`: the second it is in, or the one before where it starts one. */
export declare function secondBefore(at: bigint): number;
/**
 * `at` as a `Date`, its part of a millisecond dropped toward the past: a moment written to the
 * second, as `jiff` writes one on a clock, drops it the same way.
 */
export declare function dateAt(at: bigint): Date;
