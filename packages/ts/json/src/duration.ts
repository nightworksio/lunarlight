// A number read as a span of time, as a service names a wait in a body: Discord's `retry_after` in
// seconds, Matrix's `retry_after_ms` in milliseconds. It is read in decimal as it is written, and
// not through a double, so `2500.5` milliseconds is 2.5005 seconds exactly, as the Rust crate
// reads it.

/** What a number of time counts: `seconds`, as `1.5`, or `millis`, as `2500`. */
export type TimeUnit = 'seconds' | 'millis';

/** How many places a nanosecond is below one of each unit. */
const PLACES: Readonly<Record<TimeUnit, bigint>> = { seconds: 9n, millis: 6n };

/**
 * The longest span the Rust crate's `Duration` holds, in nanoseconds: 2^64 − 1 seconds and
 * 999,999,999 nanoseconds, which is less than 10^29.
 */
const LONGEST = (1n << 64n) * 1_000_000_000n - 1n;

/** The most places of ten a number below {@link LONGEST} has past its first digit. */
const PLACES_OF_LONGEST = 28n;

/**
 * The nanoseconds `number`, written as JSON writes a number, counts in `unit`, or nothing where it
 * is less than nothing or longer than the Rust crate's `Duration` holds. A part of a nanosecond
 * is taken as a whole one, so that a wait is never shorter than the number asks.
 *
 * @internal
 */
export function nanoseconds(number: string, unit: TimeUnit): bigint | undefined {
    const negative = number.startsWith('-');
    const [mantissa = '', exponent = '0'] = (negative ? number.slice(1) : number).split(/[eE]/u);
    const [whole = '', fraction = ''] = mantissa.split('.');
    const digits = (whole + fraction).replace(/^0+/u, '');
    if (digits === '') {
        return 0n;
    }
    if (negative) {
        return undefined;
    }
    // The number is `digits` × 10^shift nanoseconds.
    const shift = BigInt(exponent) - BigInt(fraction.length) + PLACES[unit];
    let nanos: bigint;
    if (shift >= 0n) {
        // A number no less than 10^29 is past the longest, and no power that large is built.
        if (BigInt(digits.length) - 1n + shift > PLACES_OF_LONGEST) {
            return undefined;
        }
        nanos = BigInt(digits) * 10n ** shift;
    } else {
        // The digits of whole nanoseconds, none where the number is less than one.
        const kept = BigInt(digits.length) + shift;
        const cut = kept > 0n ? Number(kept) : 0;
        const head = digits.slice(0, cut);
        nanos = (head === '' ? 0n : BigInt(head)) + (/[1-9]/u.test(digits.slice(cut)) ? 1n : 0n);
    }
    return nanos <= LONGEST ? nanos : undefined;
}
