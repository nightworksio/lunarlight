// What every identifier is read through: its spaces and separators left out, its letters made
// capitals, and the sums its check digits are worked with.

import { longerThan, upper } from '@nightworksio/lunarlight-bytes';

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
export const SPACES: readonly string[] = [' ', '\t', '\n', '\r', ' ', ' ', ' '];

/** The marks people write between an identifier's groups, as spaces are, and passed over too. */
export const SEPARATORS: readonly string[] = ['-', '.'];

/** The characters an identifier is written with, beside spaces and separators. */
export type Takes = 'digits' | 'alphanumeric' | 'vat';

const TAKES: Readonly<Record<Takes, RegExp>> = {
    digits: /^[0-9]$/,
    alphanumeric: /^[0-9A-Za-z]$/,
    // An Irish number of the old form holds `+` or `*`.
    vat: /^[0-9A-Za-z+*]$/,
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
        if (SPACES.includes(character) || SEPARATORS.includes(character)) {
            continue;
        }
        if (!TAKES[takes].test(character)) {
            throw new IdentError(scheme, 'character');
        }
        kept += character;
    }
    if (kept === '') {
        throw new IdentError(scheme, 'empty');
    }
    return upper(kept);
}

/** Whether `text` is one or more ASCII digits. */
export function digits(text: string): boolean {
    return /^[0-9]+$/.test(text);
}

/** The value of the digit `digit`, or 0 for a character that is none. */
function valueOf(digit: string): number {
    const value = digit.charCodeAt(0) - 48;
    return value >= 0 && value <= 9 ? value : 0;
}

/** The value of each digit of `text`, a character that is none as 0. */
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

/** The sum of each digit times the weight in its place, from the first, as far as both go. */
export function weighted(text: string, weights: readonly number[]): number {
    return weights
        .slice(0, text.length)
        .reduce((sum, weight, at) => sum + valueOf(text.charAt(at)) * weight, 0);
}

/**
 * The Luhn sum, modulo 10: from the right, every second digit doubled, and 9 taken from a double
 * past 9. A number whose last digit is its Luhn check gives 0.
 */
export function luhn(text: string): number {
    const sum = values(text)
        .reverse()
        .reduce((sum, digit, at) => {
            const doubled = digit * 2;
            return sum + (at % 2 === 0 ? digit : doubled >= 10 ? doubled - 9 : doubled);
        }, 0);
    return sum % 10;
}

/** Whether `text`'s digits hold to ISO 7064's MOD 11,10, its last digit the check of the others. */
export function mod11And10(text: string): boolean {
    const carry = values(text).reduce((carry, digit) => {
        return ((((carry === 0 ? 10 : carry) * 2) % 11) + digit) % 10;
    }, 5);
    return carry === 1;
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

/** Whether the day of the month of the year is one the Gregorian calendar has. */
export function realDate(year: number, month: number, day: number): boolean {
    const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
    const days = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1] ?? 0;
    return day >= 1 && day <= days;
}
