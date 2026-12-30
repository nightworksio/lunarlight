// How a value written without quotes is spelt: a boolean, an integer, a float, a date or a time as
// TOML writes one, as the Rust crate's `spelt` reads it. Reading a file leaves the spelling of
// such a value to the program the file is for; a caller that is that program asks here.

import { lower } from '@nightworksio/lunarlight-shared';
import { daysIn } from '@nightworksio/lunarlight-calendar';

/**
 * What a value written without quotes is, where it is spelt as TOML spells one, by the name every
 * language gives it: an integer of any size, the 64 bits `bare` reads one within or more; a float
 * with a fraction, an exponent or both, or `inf` or `nan`; a date and a time with the offset they
 * are at, or of no one place; a date; or a time of day.
 */
export type Spelt =
    | 'bool'
    | 'integer'
    | 'float'
    | 'offset_date_time'
    | 'local_date_time'
    | 'local_date'
    | 'local_time';

const DECIMAL = '0123456789';

/** The digits of each base an integer names by its prefix, which takes no sign. */
const BASES: readonly (readonly [prefix: string, digits: string])[] = [
    ['0x', `${DECIMAL}abcdefABCDEF`],
    ['0o', '01234567'],
    ['0b', '01'],
];

/**
 * What the value `word`, written without quotes, is, where it is spelt as TOML spells one, and
 * nothing for any other word.
 *
 * A boolean is in small letters. A decimal integer has no leading zero, and one in another base no
 * sign and a small `0x`, `0o` or `0b`; a `_` stands only between two digits, in a float's parts
 * too. A float has digits on both sides of its `.`, and `inf` and `nan` are in small letters. A
 * date is of the calendar, the 29th of February only in a leap year; a time's seconds may be left
 * out, as TOML 1.1 lets them, and are 60 at most, a leap second; an offset is `Z` or hours and
 * minutes with their `:`.
 */
export function spelt(word: string): Spelt | undefined {
    if (word === 'true' || word === 'false') {
        return 'bool';
    }
    if (integer(word)) {
        return 'integer';
    }
    return fractional(word) ? 'float' : moment(word);
}

/** Whether `part` is one or more of the characters `allowed`. */
function run(part: string, allowed: string): boolean {
    for (const digit of part) {
        if (!allowed.includes(digit)) {
            return false;
        }
    }
    return part !== '';
}

/** Whether `word` is the digits `allowed`, a `_` only between two of them. */
function digits(word: string, allowed: string): boolean {
    return word.split('_').every((part) => run(part, allowed));
}

/** Whether `word` is decimal digits with no leading zero. */
function unsigned(word: string): boolean {
    return digits(word, DECIMAL) && (word.length === 1 || !word.startsWith('0'));
}

/** `word` without the sign it starts with, if it starts with one. */
function unsign(word: string): string {
    return word.startsWith('+') || word.startsWith('-') ? word.slice(1) : word;
}

/** `text` before its first `mark` and after it, the second nothing where it holds none. */
function cut(text: string, mark: string): readonly [string, string | undefined] {
    const at = text.indexOf(mark);
    return at === -1 ? [text, undefined] : [text.slice(0, at), text.slice(at + 1)];
}

/** Whether `word` is an integer: one in a base by its prefix, or a decimal one. */
function integer(word: string): boolean {
    const based = BASES.find(([prefix]) => word.startsWith(prefix));
    return based === undefined ? unsigned(unsign(word)) : digits(word.slice(2), based[1]);
}

/**
 * Whether `word`, which is no integer, is a float: `inf` or `nan`, or a decimal integer with a
 * fraction, an exponent or both after it.
 */
function fractional(word: string): boolean {
    const body = unsign(word);
    if (body === 'inf' || body === 'nan') {
        return true;
    }
    // An exponent's `E` is its `e`, and no other letter is of a float.
    const [mantissa, exponent] = cut(lower(body), 'e');
    const [whole, fraction] = cut(mantissa, '.');
    return (
        unsigned(whole) &&
        (fraction === undefined || digits(fraction, DECIMAL)) &&
        (exponent === undefined || digits(unsign(exponent), DECIMAL))
    );
}

/** The date, the time or the two `word` is. */
function moment(word: string): Spelt | undefined {
    if (!date(word.slice(0, 10))) {
        // A time alone is of no one place: it takes no offset.
        return time(word) === false ? 'local_time' : undefined;
    }
    const rest = word.slice(10);
    if (rest === '') {
        return 'local_date';
    }
    const mark = rest.charAt(0);
    const offset = mark === 'T' || mark === 't' || mark === ' ' ? time(rest.slice(1)) : undefined;
    if (offset === undefined) {
        return undefined;
    }
    return offset ? 'offset_date_time' : 'local_date_time';
}

/** The number `text` writes in exactly `length` decimal digits. */
function number(text: string, length: number): number | undefined {
    return text.length === length && run(text, DECIMAL) ? Number(text) : undefined;
}

/** Whether `part` is two digits that write `most` or less. */
function upto(part: string, most: number): boolean {
    const written = number(part, 2);
    return written !== undefined && written <= most;
}

/** Whether `written` is a day of the calendar, as `1979-05-27`. */
function date(written: string): boolean {
    const year = number(written.slice(0, 4), 4);
    const month = number(written.slice(5, 7), 2);
    const day = number(written.slice(8), 2);
    // A month there is none of has no days, so no day is one of its.
    return (
        written.charAt(4) === '-' &&
        written.charAt(7) === '-' &&
        year !== undefined &&
        month !== undefined &&
        day !== undefined &&
        day >= 1 &&
        day <= daysIn(year, month)
    );
}

/**
 * Whether `word` is a time of day, and if so whether an offset follows it: `Z`, or hours and
 * minutes. Nothing where it is no time.
 */
function time(word: string): boolean | undefined {
    const zoned = zulu(word) ?? shifted(word);
    return clock(zoned ?? word) ? zoned !== undefined : undefined;
}

/** `word` before the `Z` it ends in, where it ends in one. */
function zulu(word: string): string | undefined {
    return word.endsWith('Z') || word.endsWith('z') ? word.slice(0, -1) : undefined;
}

/** `word` before the offset in hours and minutes it ends in, where it ends in one. */
function shifted(word: string): string | undefined {
    return shift(word.slice(-6)) ? word.slice(0, -6) : undefined;
}

/** Whether `zone` is an offset in hours and minutes, as `-08:00`. */
function shift(zone: string): boolean {
    const [hours, minutes] = cut(zone.slice(1), ':');
    return (
        (zone.startsWith('+') || zone.startsWith('-')) &&
        minutes !== undefined &&
        upto(hours, 23) &&
        upto(minutes, 59)
    );
}

/**
 * Whether `written` is a time of day, as `07:32`, `07:32:00` or `07:32:00.5`: a fraction only of
 * its seconds.
 */
function clock(written: string): boolean {
    const [whole, fraction] = cut(written, '.');
    const seconds = whole.slice(5);
    return (
        whole.charAt(2) === ':' &&
        upto(whole.slice(0, 2), 23) &&
        upto(whole.slice(3, 5), 59) &&
        (seconds === ''
            ? fraction === undefined
            : seconds.startsWith(':') &&
              upto(seconds.slice(1), 60) &&
              (fraction === undefined || run(fraction, DECIMAL)))
    );
}
