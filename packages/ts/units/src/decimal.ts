// A number read as a length of time exactly as it is written in decimal, as a service names a wait:
// `Retry-After: 1.5`, Discord's `retry_after` in seconds, Matrix's `retry_after_ms` in milliseconds.
// It is read as it is written, and not through a double, so `2500.5` milliseconds is 2.5005 seconds
// exactly and `0.1` seconds a tenth of one, as the Rust crate's `time::decimal` reads it.

import { trimmedEnd } from '@nightworksio/lunarlight-bytes';

import { type TimeUnit, millisecondsOf } from './time.ts';

/** How many places a nanosecond is below a millisecond, the unit a length of a unit is counted in. */
const PLACES_BELOW_A_MILLISECOND = 6;

/**
 * A number as JSON writes one, with zeros allowed before its digits: its sign, its whole digits, its
 * fraction and its exponent.
 */
const NUMBER = /^(-?)(\d+)(?:\.(\d+))?(?:[eE]([+-]?\d+))?$/u;

/**
 * The longest length the Rust crate's `Duration` holds, in nanoseconds: 2^64 − 1 seconds and
 * 999,999,999 nanoseconds, which is less than 10^29.
 */
const LONGEST = (1n << 64n) * 1_000_000_000n - 1n;

/** The most places of ten a number below {@link LONGEST} has past its first digit. */
const PLACES_OF_LONGEST = 28;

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
 *
 * Its time is linear in the text, as the crate's is: the number's size is told from where its
 * first digit stands before anything is multiplied, so a number of a million digits past the
 * longest is refused at once, and one within it is multiplied a digit at a time, its digits below a
 * nanosecond counted only by whether one of them is not zero, as each may carry.
 */
export function readDecimalDuration(number: string, unit: TimeUnit): bigint | undefined {
    const parts = NUMBER.exec(number);
    if (parts === null) {
        return undefined;
    }
    const fraction = parts[3] ?? '';
    const written = String(parts[2]) + fraction;
    // The significant digits are those from `first` up to `end`, without the zeros either side.
    const first = written.search(/[^0]/u);
    if (first < 0) {
        return 0n;
    }
    if (parts[1] === '-') {
        return undefined;
    }
    const end = trimmedEnd(written, '0').length;
    // The number is the digits from `first` to `end` × 10^shift nanoseconds, then × the unit's
    // milliseconds; its first digit stands `lead` places up. An exponent of more digits than a
    // double holds exactly is far past anything the text can bring back, and is read as the
    // nearest double, an infinity among them, which is as far.
    const shift =
        Number(parts[4] ?? '') -
        fraction.length +
        written.length -
        end +
        PLACES_BELOW_A_MILLISECOND;
    const lead = shift + end - first - 1;
    // Times the unit's milliseconds, it is at least 10^lead, so past the longest from there.
    if (lead > PLACES_OF_LONGEST) {
        return undefined;
    }
    const nanos = times(written.slice(first, end), shift, millisecondsOf(unit));
    return nanos <= LONGEST ? nanos : undefined;
}

/**
 * The whole nanoseconds of `digits` × 10^shift × `factor`, a part of one taken as a whole one:
 * worked a digit at a time from the last, as the Rust crate's `times` works it, each digit and the
 * carry within what a number holds exactly. The digits of the product below a nanosecond are
 * counted only by whether one is not zero; those above it are at most 38, as the number was held
 * below 10^38 before.
 */
function times(digits: string, shift: number, factor: number): bigint {
    const above: number[] = [];
    let below = false;
    let carry = 0;
    for (let at = digits.length - 1, place = shift; at >= 0 || carry > 0; at -= 1, place += 1) {
        // At most 9 × 604,800,000 and a carry below the factor: far within what a number holds.
        const value = (at >= 0 ? Number(digits[at]) * factor : 0) + carry;
        const digit = value % 10;
        carry = Math.floor(value / 10);
        if (place >= 0) {
            above.push(digit);
        } else if (digit !== 0) {
            below = true;
        }
    }
    const zeros = '0'.repeat(Math.max(shift, 0));
    const head = above.toReversed().join('') + zeros;
    return BigInt(head) + (below ? 1n : 0n);
}
