// What every identifier is read through: its spaces and separators left out, its letters made
// capitals, and the sums its check digits are worked with.

import { longerThan, upper } from '@nightworksio/lunarlight-shared';
import { daysIn } from '@nightworksio/lunarlight-calendar';

import { IdentError, type Scheme } from './error.ts';

/**
 * The most bytes of UTF-8 a text may be to be read. The longest identifier here, an IBAN of 34
 * characters printed in groups, is not half of it; a longer text is no identifier, and is refused
 * before any of it is read.
 */
export const MOST_BYTES = 64;

/**
 * The spaces passed over between an identifier's groups: ASCII's, and the no-break and thin
 * spaces a word processor and a web page put between them so that a number is not cut at the end
 * of a line.
 */
export const SPACES: readonly string[] = [' ', '\t', '\n', '\r', '\u00a0', '\u2009', '\u202f'];

/** The marks people write between an identifier's groups, as spaces are, and passed over too. */
export const SEPARATORS: readonly string[] = ['-', '.'];

/** The characters an identifier is written with, beside spaces and separators. */
export type Takes = 'digits' | 'alphanumeric' | 'vat';

/** What each kind of identifier is written with, all of it, once its spaces are left out. */
const TAKES: Readonly<Record<Takes, RegExp>> = {
    digits: /^\d*$/,
    alphanumeric: /^[0-9A-Za-z]*$/,
    // An Irish number of the old form holds `+` or `*`.
    vat: /^[0-9A-Za-z+*]*$/,
};

/**
 * `text` with its spaces and separators left out and its ASCII letters made capitals, refused
 * where it is longer than `MOST_BYTES`, holds a character `takes` does not, or holds nothing else.
 */
export function compact(text: string, scheme: Scheme, takes: Takes): string {
    if (longerThan(text, MOST_BYTES)) {
        throw new IdentError(scheme, 'too_long');
    }
    let kept = '';
    for (const character of text) {
        if (!SPACES.includes(character) && !SEPARATORS.includes(character)) {
            kept += character;
        }
    }
    if (!TAKES[takes].test(kept)) {
        throw new IdentError(scheme, 'character');
    }
    if (kept === '') {
        throw new IdentError(scheme, 'empty');
    }
    return upper(kept);
}

/** Whether `text` is one or more ASCII digits. */
export function digits(text: string): boolean {
    return /^\d+$/.test(text);
}

/** Whether `text` is one or more ASCII capitals. */
export function capitals(text: string): boolean {
    return /^[A-Z]+$/.test(text);
}

/** The value of the digit `digit`: each caller has held its text to digits first. */
function valueOf(digit: string): number {
    return Number(digit.codePointAt(0)) - 48;
}

/** The value of each digit of `text`. */
export function values(text: string): number[] {
    return Array.from(text, valueOf);
}

/** The number the digits of `text` write: no more than nine are ever read as one. */
export function decimal(text: string): number {
    return values(text).reduce((sum, digit) => sum * 10 + digit, 0);
}

/**
 * The number `text`'s digits write, modulo `modulus`, worked a digit at a time so that a number
 * of any length is read: 0 for a modulus of 0.
 */
export function modulo(text: string, modulus: number): number {
    return modulus === 0
        ? 0
        : values(text).reduce((left, digit) => (left * 10 + digit) % modulus, 0);
}

/**
 * The sum of each digit times the weight in its place, from the first: a digit past the last
 * weight weighs nothing, as a check digit does in the sum it is the check of.
 */
export function weighted(text: string, weights: readonly number[]): number {
    return values(text).reduce((sum, digit, at) => sum + digit * (weights[at] ?? 0), 0);
}

/**
 * The Luhn sum, modulo 10: from the right, every second digit doubled, and 9 taken from a double
 * past 9. A number whose last digit is its Luhn check gives 0.
 */
export function luhn(text: string): number {
    const sum = values(text)
        .reverse()
        .reduce((sum, digit, at) => sum + (at % 2 === 0 ? digit : doubledDigit(digit)), 0);
    return sum % 10;
}

/** What Luhn adds for `digit` doubled: the sum of the double's digits, 9 less than a double past 9. */
function doubledDigit(digit: number): number {
    const doubled = digit * 2;
    return doubled >= 10 ? doubled - 9 : doubled;
}

/** Whether `text`'s digits hold to ISO 7064's MOD 11,10, its last digit the check of the others. */
export function mod11And10(text: string): boolean {
    const carry = values(text).reduce((carry, digit) => {
        return ((((carry === 0 ? 10 : carry) * 2) % 11) + digit) % 10;
    }, 5);
    return carry === 1;
}

/**
 * The weights of the 11-test, from the first of its nine digits to the last. The last digit's
 * weight is -1, written as 10, which is the same modulo 11 and keeps the sum from going below
 * nothing.
 */
const ELEVEN_TEST: readonly number[] = [9, 8, 7, 6, 5, 4, 3, 2, 10];

/**
 * Whether `digits` are nine ASCII digits that pass the 11-test: the first eight weighed from 9 down
 * to 2 and the last by -1, to a sum that divides by eleven.
 *
 * It is the check of a Dutch citizen service number (BSN) and of a company's RSIN, which a Dutch VAT
 * number given out before 2020 is made of, and about one in eleven runs of nine digits passes it.
 * Nine zeros pass the sum, and are no number anyone is given: a caller that tells a number from a
 * run of digits refuses them as well. It reads bytes, so that a scanner asks it of what it found as
 * it is, and a run of a megabyte is refused by its length before any of it is read.
 */
export function elevenTest(digits: Uint8Array): boolean {
    return (
        digits.length === ELEVEN_TEST.length &&
        digits.every((byte) => byte >= 0x30 && byte <= 0x39) &&
        weighted(String.fromCodePoint(...digits), ELEVEN_TEST) % 11 === 0
    );
}

/**
 * What is left modulo 97 of `text` read as ISO 7064's MOD 97-10 reads it, a digit as itself and a
 * capital as the two digits of its place after the digits, `A` as 10 and `Z` as 35; `undefined`
 * where a character is neither.
 *
 * It is the check of an IBAN, whose remainder is 1 with its first four characters moved to its end,
 * of a Dutch sole trader's VAT number, with `NL` before it, and of a creditor's reference. It is
 * read in capitals, as each of them is written once its spaces are left out.
 */
export function mod97And10(text: string): number | undefined {
    return /^[0-9A-Z]*$/.test(text) ? mod97(text) : undefined;
}

/**
 * What `text` leaves modulo 97 by ISO 7064's MOD 97-10, a digit as itself and a capital as 10 to
 * 35, as an IBAN and a Dutch sole trader's VAT number are worked.
 */
export function mod97(text: string): number {
    let left = 0;
    for (const character of text) {
        const value = Number.parseInt(character, 36);
        left = (left * (value < 10 ? 10 : 100) + value) % 97;
    }
    return left;
}

/**
 * Whether `day` of `month`, from 1 to 12, in `year` is a day of the Gregorian calendar, run back past
 * the year it was taken up in: 29 February is one in a year that is a multiple of 4 and not of 100,
 * or of 400.
 *
 * The personal numbers some countries give a VAT number from begin with a birth date, which is held
 * to it, and a caller that reads a date of its own, as a scanner does of a timestamp, holds that
 * date to the same calendar.
 *
 * Each of the three is a whole number from 0 to 2^32 - 1, as the Rust crate takes them: any other
 * number, a fraction or a year before the common era among them, is no such date.
 */
export function realDate(year: number, month: number, day: number): boolean {
    const whole = [year, month, day].every(
        (part) => Number.isInteger(part) && part >= 0 && part <= 0xff_ff_ff_ff,
    );
    return whole && day >= 1 && day <= daysIn(year, month);
}
