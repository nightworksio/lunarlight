import { type TimeUnit } from './time.ts';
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
export declare function readDecimalDuration(number: string, unit: TimeUnit): bigint | undefined;
