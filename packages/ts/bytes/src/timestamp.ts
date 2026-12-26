// The moments the Rust crates' timestamps hold, as every package that bounds a time reads them.
//
// They are the range of the `jiff` crate's timestamps, which a crate cannot give a twin as a
// table: the twins hold the numbers here once, in seconds and in milliseconds, so that no two of
// them can come to hold a different range.

/** The earliest second a timestamp holds, since 1970: -009999-01-02T01:59:59Z. */
export const EARLIEST_TIMESTAMP = -377_705_023_201;

/** The last second a timestamp holds, since 1970: 9999-12-30T22:00:00Z. */
export const LATEST_TIMESTAMP = 253_402_207_200;

/** {@link EARLIEST_TIMESTAMP} in milliseconds. */
export const EARLIEST_TIMESTAMP_MILLIS: number = EARLIEST_TIMESTAMP * 1000;

/** The last millisecond a timestamp holds, the last of {@link LATEST_TIMESTAMP}'s second. */
export const LATEST_TIMESTAMP_MILLIS: number = LATEST_TIMESTAMP * 1000 + 999;

/**
 * The whole seconds since 1970 `date` is in, as a Rust crate's timestamp counts them, truncated
 * toward 1970; nothing where it is no moment a timestamp holds: an Invalid Date, or one before
 * {@link EARLIEST_TIMESTAMP_MILLIS} or past {@link LATEST_TIMESTAMP_MILLIS}.
 */
export function secondsOf(date: Date): number | undefined {
    const at = date.getTime();
    return at >= EARLIEST_TIMESTAMP_MILLIS && at <= LATEST_TIMESTAMP_MILLIS
        ? Math.trunc(at / 1000)
        : undefined;
}

/** `date` in milliseconds since 1970: a `RangeError` where it is no time, an Invalid Date. */
export function millisOf(date: Date): number {
    const at = date.getTime();
    if (Number.isNaN(at)) {
        throw new RangeError('the time is not a valid date');
    }
    return at;
}

/**
 * The millisecond `wait` milliseconds after `now`, or {@link LATEST_TIMESTAMP_MILLIS} where that
 * is past it: the deadline of a wait, as the Rust crate `lunarlight-clock`'s `later` tells it.
 */
export function millisLater(now: number, wait: number): number {
    return Math.min(now + wait, LATEST_TIMESTAMP_MILLIS);
}
