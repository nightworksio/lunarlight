// A number, with the sign and the unit it is written with.

import { cut } from '@nightworksio/lunarlight-shared';

import { DIGITS, among, isLetter } from './written.ts';

/** The signs a number starts with: plus, the hyphen and the minus sign. */
const SIGNS = '+-\u2212';

/**
 * The spaces between a number and its unit: the space, the no-break space and the narrow no-break
 * space.
 */
const SPACES = ' \u00a0\u202f';

/** The units that are a mark and no letters: per cent, per mille and the degree. */
const UNIT_MARKS: ReadonlySet<string> = new Set(['%', '\u2030', '\u00b0']);

/**
 * The most letters of a unit, and of what it is counted per: `km`, `kWh`, `mmHg`. A longer word
 * after a number is a word, `5 apples`.
 */
export const UNIT_LETTERS = 4;

/**
 * The prefixes of a number written in another base than ten, as code writes one, each with the
 * digits it is written in: `0x1F`, `0b101`, `0o17`.
 */
const RADIXES: readonly (readonly [prefix: string, digits: string])[] = [
    ['0x', '0123456789abcdefABCDEF'],
    ['0b', '01'],
    ['0o', '01234567'],
];

/**
 * Whether `text` is a number: digits, parted by `.` or `,` in either part, with a sign before
 * them, an exponent after them, `1e10` or `6.02E-23`, and a unit after that, where there is one; or
 * a number of code in another base, `0xFF`, `0b1010` or `0o755`, with a sign where there is one.
 *
 * Which of `.` and `,` parts the thousands is not asked: `1,234.56` and `1.234,56` are both
 * numbers, and so is `1.2.3`. The digits are ASCII's, and a prefix and an exponent's `e` are of
 * either case.
 */
export function isNumber(text: string): boolean {
    const unsigned = among(SIGNS, text[0]) ? text.slice(1) : text;
    if (isRadix(unsigned)) {
        return true;
    }
    // A fraction may be written without its zero, `.5`.
    const whole = among('.,', unsigned[0]) ? unsigned.slice(1) : unsigned;
    const length = digits(whole);
    const after = whole.slice(length);
    const unit = after.slice(exponent(after));
    return length > 0 && (unit === '' || isUnit(among(SPACES, unit[0]) ? unit.slice(1) : unit));
}

/** Whether `text` is a number of code in another base than ten: a prefix and a digit or more of its base. */
function isRadix(text: string): boolean {
    return RADIXES.some(
        ([prefix, base]) =>
            text.slice(0, prefix.length).toLowerCase() === prefix &&
            text.length > prefix.length &&
            Array.from(text.slice(prefix.length)).every((digit) => base.includes(digit)),
    );
}

/**
 * How many code units at the front of `text` are an exponent: `e` or `E`, a sign where there is
 * one, and digits. None where they are not, so `4e` is a number with a unit.
 */
function exponent(text: string): number {
    if (!among('eE', text[0])) {
        return 0;
    }
    const sign = among('+-', text[1]) ? 1 : 0;
    let length = 0;
    while (among(DIGITS, text[1 + sign + length])) {
        length += 1;
    }
    return length === 0 ? 0 : 1 + sign + length;
}

/**
 * How many code units at the front of `text` are digits, and separators that stand between two
 * digits.
 */
function digits(text: string): number {
    let at = 0;
    for (;;) {
        const parts = among('.,', text[at]) && at > 0 && among(DIGITS, text[at + 1]);
        if (!(among(DIGITS, text[at]) || parts)) {
            return at;
        }
        at += 1;
    }
}

/**
 * Whether `unit` is one: a mark alone, or a few letters, with a degree sign before them (`°C`) or
 * a slash and a few more after them (`km/h`).
 */
function isUnit(unit: string): boolean {
    if (UNIT_MARKS.has(unit)) {
        return true;
    }
    const named = unit.startsWith('\u00b0') ? unit.slice(1) : unit;
    const parts = cut(named, '/');
    return parts === undefined ? isShort(named) : isShort(parts[0]) && isShort(parts[1]);
}

/** Whether `letters` is letters alone, {@link UNIT_LETTERS} at most. */
function isShort(letters: string): boolean {
    const characters = Array.from(letters);
    return (
        characters.length >= 1 &&
        characters.length <= UNIT_LETTERS &&
        characters.every((character) => isLetter(character))
    );
}
