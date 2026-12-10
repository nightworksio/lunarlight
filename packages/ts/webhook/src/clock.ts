// The time as every implementation reads it, which is as the Rust crate's clock names it.

/**
 * The earliest and the latest instant there is: those the Rust crate's clock names, about the years
 * -9999 and 9999. A time outside them cannot be handed to the wasm module, so the package's own code
 * reads one the way the module is handed it, and the two answer the same.
 */
export const EARLIEST = '-009999-01-02T01:59:59Z';
export const LATEST = '9999-12-30T22:00:00.999Z';

/** {@link EARLIEST}, in milliseconds. */
export const FIRST: number = Date.parse(EARLIEST);

/** {@link LATEST}, in milliseconds. */
export const LAST: number = Date.parse(LATEST);

/**
 * `now` in milliseconds. One that cannot be named, or that is no time, is the earliest there is,
 * which every signed time is outside the tolerance of.
 */
export function instant(now: Date): number {
    const at = now.getTime();
    return at >= FIRST && at <= LAST ? at : FIRST;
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
    return Math.min(Math.max(at, FIRST), LAST);
}
