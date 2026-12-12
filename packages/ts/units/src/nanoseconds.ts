// A length of time held as a `bigint` of nanoseconds, as `readDecimalDuration` reads one and the
// Rust crates hold a `Duration`, turned into the units a caller writes it in, each as the `Duration`
// method of that name turns it: whole milliseconds, whole seconds, or seconds with their fraction.

/** The nanoseconds of a millisecond. */
const MILLISECOND = 1_000_000n;

/** The nanoseconds of a second. */
const SECOND = 1_000_000_000n;

/**
 * The whole milliseconds of `nanos`, a part of one left out, as `Duration::as_millis` counts them:
 * the wait a deadline counted in milliseconds is given. A length past 2^53 milliseconds, some
 * 285,000 years, is the nearest number there is.
 */
export function wholeMilliseconds(nanos: bigint): number {
    return Number(nanos / MILLISECOND);
}

/** The whole seconds of `nanos`, a part of one left out, as `Duration::as_secs` counts them. */
export function wholeSeconds(nanos: bigint): bigint {
    return nanos / SECOND;
}

/**
 * `nanos` in seconds, as `Duration::as_secs_f64` makes them: its whole seconds and its nanoseconds
 * each made a number, and the second divided into seconds and added, so that the sum rounds as the
 * crate's does.
 */
export function floatSeconds(nanos: bigint): number {
    return Number(nanos / SECOND) + Number(nanos % SECOND) / 1e9;
}

/**
 * `nanos` in seconds, written as Rust writes the `f64` that `Duration::as_secs_f64` makes: the
 * fewest digits that read back as it, and never an exponent, where JavaScript writes one below a
 * millionth and from 10^21. So a wait of a tenth of a microsecond is `0.0000001` and not `1e-7`.
 */
export function writeSeconds(nanos: bigint): string {
    const written = String(floatSeconds(nanos));
    const [digits, exponent] = written.split('e') as [string, string?];
    if (exponent === undefined) {
        return written;
    }
    // The digits are one before a point and the rest after it, the exponent how far the point moves.
    const [lead, rest = ''] = digits.split('.') as [string, string?];
    // JavaScript writes an exponent with its sign, and only below a millionth and from 10^21, so the
    // sign alone says which way the point moves.
    const moved = Number(exponent);
    return exponent.startsWith('-')
        ? `0.${'0'.repeat(-moved - 1)}${lead}${rest}`
        : `${lead}${rest}${'0'.repeat(moved - rest.length)}`;
}
