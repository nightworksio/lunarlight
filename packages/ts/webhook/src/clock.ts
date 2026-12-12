// The time as every implementation reads it, which is as the Rust crate's clock names it.
//
// The earliest and the latest instant there is are those the Rust crate's clock names, about the
// years -9999 and 9999, which bytes holds once for every package. A time outside them cannot be
// handed to the wasm module, so the package's own code reads one the way the module is handed it,
// and the two answer the same.

import { EARLIEST_TIMESTAMP_MILLIS, LATEST_TIMESTAMP_MILLIS } from '@nightworksio/lunarlight-bytes';

/**
 * `now` in milliseconds. One that cannot be named, or that is no time, is the earliest there is,
 * which every signed time is outside the tolerance of.
 */
export function instant(now: Date): number {
    const at = now.getTime();
    // One before the earliest is the earliest either way, so only one past the latest, or none, is
    // told apart.
    return at <= LATEST_TIMESTAMP_MILLIS
        ? Math.max(at, EARLIEST_TIMESTAMP_MILLIS)
        : EARLIEST_TIMESTAMP_MILLIS;
}

/**
 * The whole second `now` is in, counted from 1970 and rounded down, as the Rust crate's clock counts
 * it: half a second before 1970 is the second before it.
 */
export function secondsOf(now: Date): number {
    return Math.floor(instant(now) / 1000);
}

/** The instant nearest to `at`, in milliseconds, that can be named. */
export function nearest(at: number): number {
    return Math.min(Math.max(at, EARLIEST_TIMESTAMP_MILLIS), LATEST_TIMESTAMP_MILLIS);
}
