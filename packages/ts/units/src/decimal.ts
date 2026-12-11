// A number read as a length of time exactly as it is written in decimal, as a service names a wait:
// `Retry-After: 1.5`, Discord's `retry_after` in seconds, Matrix's `retry_after_ms` in milliseconds.
// It is read as it is written, and not through a double, so `2500.5` milliseconds is 2.5005 seconds
// exactly and `0.1` seconds a tenth of one, as the Rust crate's `time::decimal` reads it.

import { type TimeUnit, millisecondsOf } from './time.ts';

/** How many places a nanosecond is below a millisecond, the unit a length of a unit is counted in. */
const PLACES_BELOW_A_MILLISECOND = 6n;

/** A number as JSON writes one, with zeros allowed before its digits. */
const NUMBER = /^-?[0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?$/u;

/**
 * The longest length the Rust crate's `Duration` holds, in nanoseconds: 2^64 − 1 seconds and
 * 999,999,999 nanoseconds, which is less than 10^29.
 */
const LONGEST = (1n << 64n) * 1_000_000_000n - 1n;

/** The most places of ten a number below {@link LONGEST} has past its first digit. */
const PLACES_OF_LONGEST = 28n;

/**
 * The nanoseconds `number` counts in `unit`, read in decimal exactly as it is written: digits, a
 * fraction after a point and an exponent after an `e` or an `E` where it has them, and zeros before
 * its digits, as a header may write them. A part of a nanosecond is taken as a whole one, so that a
 * wait is never shorter than the number asks; zero, `-0` among its spellings, is none. A caller
 * whose text has a grammar of its own, such as a header's digits with no exponent, holds the text
 * to it first.
 *
 * Nothing for a text that is no such number, a number below nothing, or one longer than the Rust
 * crate's `Duration` holds, 2^64 seconds less a nanosecond.
 */
export function readDecimalDuration(number: string, unit: TimeUnit): bigint | undefined {
    if (!NUMBER.test(number)) {
        return undefined;
    }
    const negative = number.startsWith('-');
    const [mantissa = '', exponent = '0'] = (negative ? number.slice(1) : number).split(/[eE]/u);
    const [whole = '', fraction = ''] = mantissa.split('.');
    const significant = (whole + fraction).replace(/^0+/u, '');
    if (significant === '') {
        return 0n;
    }
    if (negative) {
        return undefined;
    }
    // Multiplied before any digit is dropped, since a minute and longer is no power of ten of a
    // nanosecond.
    const digits = (BigInt(significant) * BigInt(millisecondsOf(unit))).toString();
    // The number is `digits` × 10^shift nanoseconds.
    const shift = BigInt(exponent) - BigInt(fraction.length) + PLACES_BELOW_A_MILLISECOND;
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
