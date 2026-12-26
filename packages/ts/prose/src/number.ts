// A number, with the sign and the unit it is written with.

import { cut } from '@nightworksio/lunarlight-bytes';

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
 * Whether `text` is a number: digits, parted by `.` or `,` in either part, with a sign before
 * them and a unit after them where there is one.
 *
 * Which of `.` and `,` parts the thousands is not asked: `1,234.56` and `1.234,56` are both
 * numbers, and so is `1.2.3`. The digits are ASCII's.
 */
export function isNumber(text: string): boolean {
    const unsigned = among(SIGNS, text[0]) ? text.slice(1) : text;
    // A fraction may be written without its zero, `.5`.
    const whole = among('.,', unsigned[0]) ? unsigned.slice(1) : unsigned;
    const length = digits(whole);
    const unit = whole.slice(length);
    return length > 0 && (unit === '' || isUnit(among(SPACES, unit[0]) ? unit.slice(1) : unit));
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
