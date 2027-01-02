// The time as every implementation reads it, which is as the Rust crate's clock names it.
//
// The earliest and the latest instant there is are those the Rust crate's clock names, about the
// years -9999 and 9999, which bytes holds once for every package. A time outside them cannot be
// handed to the wasm module, so the package's own code reads one the way the module is handed it,
// and the two answer the same.

import { type Instant, instantOf } from '@nightworksio/lunarlight-handoff';
import {
    EARLIEST_TIMESTAMP_MILLIS,
    LATEST_TIMESTAMP_MILLIS,
    secondInDate,
} from '@nightworksio/lunarlight-shared';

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
 * The whole second {@link instant} reads `now` as, counted from 1970 and rounded down as bytes'
 * `secondInDate` counts it and the Rust crate's clock does: half a second before 1970 is the second
 * before it.
 */
export function secondAt(now: Date): number {
    return secondInDate(new Date(instant(now)));
}

/** The instant nearest to `at`, in milliseconds, that can be named. */
export function nearest(at: number): number {
    return Math.min(Math.max(at, EARLIEST_TIMESTAMP_MILLIS), LATEST_TIMESTAMP_MILLIS);
}

/**
 * `at` as the wasm module is handed a time, read as {@link instant} reads it: the module is handed
 * the time a clock tells, and the package's own code reads the same time.
 */
export function handedAt(at: Date): Instant {
    return instantOf(new Date(instant(at)));
}
