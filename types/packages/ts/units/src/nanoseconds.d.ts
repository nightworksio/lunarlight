/**
 * The whole milliseconds of `nanos`, a part of one left out, as `Duration::as_millis` counts them:
 * the wait a deadline counted in milliseconds is given. A length past 2^53 milliseconds, some
 * 285,000 years, is the nearest number there is.
 */
export declare function wholeMilliseconds(nanos: bigint): number;
/** The whole seconds of `nanos`, a part of one left out, as `Duration::as_secs` counts them. */
export declare function wholeSeconds(nanos: bigint): bigint;
/**
 * `nanos` in seconds, as `Duration::as_secs_f64` makes them: its whole seconds and its nanoseconds
 * each made a number, and the second divided into seconds and added, so that the sum rounds as the
 * crate's does.
 */
export declare function floatSeconds(nanos: bigint): number;
/**
 * `nanos` in seconds, written as Rust writes the `f64` that `Duration::as_secs_f64` makes: the
 * fewest digits that read back as it, and never an exponent, where JavaScript writes one below a
 * millionth and from 10^21. So a wait of a tenth of a microsecond is `0.0000001` and not `1e-7`.
 */
export declare function writeSeconds(nanos: bigint): string;
