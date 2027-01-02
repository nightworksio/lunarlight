// The whole second an instant is in, as the Rust crate `lunarlight-clock`'s `whole_second` counts it.

/**
 * The whole second the instant `millis` milliseconds after 1970 is in, counted from 1970 and
 * rounded down, as a time written in whole seconds counts it: half a second before 1970 is in the
 * last second before it, not in the first after it, as rounding toward zero would put it.
 */
export function wholeSecond(millis: number): number {
    return Math.floor(millis / 1000);
}
