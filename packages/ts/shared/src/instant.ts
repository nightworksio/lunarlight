// An instant to the nanosecond, as every package that holds one past the millisecond holds it: the
// nanoseconds since 1970 in a `bigint`, as `Temporal.Instant` holds one in `epochNanoseconds` and as
// the Rust crates' `jiff` timestamps count one. A `Date` holds no more than milliseconds, and a
// float no nanoseconds this far from 1970, so a pair of seconds and nanoseconds would be a second
// form of the same instant, with its own arithmetic to drift.

import { LATEST_TIMESTAMP } from './timestamp.ts';

/** The nanoseconds in a second. */
const NANOS_PER_SECOND = 1_000_000_000n;

/** The nanoseconds in a millisecond. */
const NANOS_PER_MILLISECOND = 1_000_000n;

/** The last instant a timestamp holds: the last nanosecond of {@link LATEST_TIMESTAMP}. */
export const LATEST_INSTANT: bigint = (BigInt(LATEST_TIMESTAMP) + 1n) * NANOS_PER_SECOND - 1n;

/**
 * The instant `at` is, to the millisecond it holds.
 *
 * @throws {RangeError} where `at` is an Invalid Date, which is no instant
 */
export function epochNanos(at: Date): bigint {
    return BigInt(at.getTime()) * NANOS_PER_MILLISECOND;
}

/** The instant the whole second `second` since 1970 starts at. */
export function nanosAt(second: number): bigint {
    return BigInt(second) * NANOS_PER_SECOND;
}

/**
 * The whole seconds of `at`, its part of a second dropped toward 1970, as `jiff`'s `as_second`
 * drops it: half a second before 1970 is in its second 0.
 */
export function asSecond(at: bigint): number {
    return Number(at / NANOS_PER_SECOND);
}

/**
 * The whole second `at` is in, counted from 1970 and rounded down, as a time written in whole
 * seconds counts it and the Rust crates' clock names it: half a second before 1970 is in the second
 * before it, -1.
 */
export function secondIn(at: bigint): number {
    const toward = at / NANOS_PER_SECOND;
    return Number(toward * NANOS_PER_SECOND > at ? toward - 1n : toward);
}

/**
 * The whole second `date` is in, counted as {@link secondIn} counts an instant's: rounded down, so
 * half a second before 1970 is in the second before it. A date that holds no time is in no second,
 * and is `NaN`, which every bound a caller holds a second to refuses.
 */
export function secondInDate(date: Date): number {
    return Number.isNaN(date.getTime()) ? Number.NaN : secondIn(epochNanos(date));
}

/** The nanoseconds of `at` past {@link secondIn}'s second, from 0 to 999 999 999. */
export function nanosPast(at: bigint): number {
    return Number(at - nanosAt(secondIn(at)));
}

/** The last whole second before `at`: the second it is in, or the one before where it starts one. */
export function secondBefore(at: bigint): number {
    return secondIn(at - 1n);
}

/**
 * `at` as a `Date`, its part of a millisecond dropped toward the past: a moment written to the
 * second, as `jiff` writes one on a clock, drops it the same way.
 */
export function dateAt(at: bigint): Date {
    const millis = at / NANOS_PER_MILLISECOND;
    return new Date(Number(millis * NANOS_PER_MILLISECOND > at ? millis - 1n : millis));
}
