// An instant to the nanosecond, as the Rust crate's `jiff` holds a window's bounds and a busy
// stretch cut to them: nanoseconds from 1970 in a `bigint`, as `Temporal.Instant` counts them,
// since a `Date` holds no more than milliseconds and a float no nanoseconds this far from 1970.
// Every other instant here is a whole second, which a `Date` and a number hold exactly.

/** The nanoseconds in a second. */
const NANOS_PER_SECOND = 1_000_000_000n;

/** The nanoseconds in a millisecond. */
const NANOS_PER_MILLISECOND = 1_000_000n;

/**
 * The nanoseconds from 1970 to `at`.
 *
 * @throws {RangeError} where `at` is an invalid `Date`, which is no instant
 */
export function epochNanos(at: Date): bigint {
    return BigInt(at.getTime()) * NANOS_PER_MILLISECOND;
}

/** The nanoseconds from 1970 to the whole second `at`. */
export function nanosAt(at: number): bigint {
    return BigInt(at) * NANOS_PER_SECOND;
}

/**
 * The whole seconds of `at`, its part of a second dropped toward 1970, as `jiff`'s `as_second`
 * drops it.
 */
export function wholeSecondOf(at: bigint): number {
    return Number(at / NANOS_PER_SECOND);
}

/** The last whole second before `at`. */
export function secondBefore(at: bigint): number {
    const whole = at / NANOS_PER_SECOND;
    return Number(whole * NANOS_PER_SECOND < at ? whole : whole - 1n);
}

/**
 * `at` as a `Date`, its part of a millisecond dropped toward the past: a moment written to the
 * second, as `jiff` writes one on a clock, drops it the same way.
 */
export function dateAt(at: bigint): Date {
    const millis = at / NANOS_PER_MILLISECOND;
    return new Date(Number(millis * NANOS_PER_MILLISECOND > at ? millis - 1n : millis));
}
