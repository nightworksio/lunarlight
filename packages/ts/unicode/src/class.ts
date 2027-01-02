// What Unicode says of one character, each read the first time it is asked from one table of the
// Rust crate's: whether it is a letter, a small letter, a number, a combining mark or of a word,
// and the small letter of a capital.
//
// An engine's own `\p{Alphabetic}` and `toLowerCase` answer by the Unicode it was built with, which
// is another in another runtime, and so does Rust's `char::is_alphabetic` in another toolchain. A
// package whose answer has to be the crate's in each of them asks these, which are of the version
// every table is of. Each is asked of a code point, so a character past the first plane is one.

import { ALPHABETIC, LOWERCASE, MARKS, NUMERIC, SMALL_LETTERS, WORD } from './data.ts';
import { after, pointOf, Runs, runOf, wordsOf } from './runs.ts';

/** Each set once it is read, the first time a character is asked of it. */
const READ: {
    letters?: Runs;
    small?: Runs;
    numbers?: Runs;
    marks?: Runs;
    parts?: Runs;
    capitals?: readonly (readonly [number, number, number])[];
} = {};

/**
 * Whether `code` is alphabetic, as Unicode's derived property Alphabetic says: a letter of any
 * script, a letter number such as `Ⅷ`, or a mark that is a part of a letter, such as the vowel
 * signs of the scripts of India.
 *
 * ```ts
 * isAlphabetic(0xe9); // true, é
 * isAlphabetic(0x301); // false, a combining acute accent
 * ```
 */
export function isAlphabetic(code: number): boolean {
    READ.letters ??= Runs.line(ALPHABETIC, 'Alphabetic');
    return READ.letters.has(code);
}

/** Whether `code` is a small letter, as Unicode's Lowercase says. Each one is alphabetic. */
export function isLowercase(code: number): boolean {
    READ.small ??= Runs.line(LOWERCASE, 'Lowercase');
    return READ.small.has(code);
}

/**
 * Whether `code` is a number of any kind: its general category is Nd, Nl or No, so a digit of any
 * script, a letter number such as `Ⅷ` and a fraction such as `½` are numbers, and `一` is a letter.
 */
export function isNumeric(code: number): boolean {
    READ.numbers ??= Runs.line(NUMERIC, 'N');
    return READ.numbers.has(code);
}

/** Whether `code` is alphabetic or a number of any kind. */
export function isAlphanumeric(code: number): boolean {
    return isAlphabetic(code) || isNumeric(code);
}

/**
 * Whether `code` is a combining mark: its general category is Mn, Mc or Me. A mark changes the
 * character before it: `e` and U+0301 show as `é`.
 */
export function isMark(code: number): boolean {
    READ.marks ??= Runs.line(MARKS, 'mark');
    return READ.marks.has(code);
}

/**
 * Whether `code` is of a word, where a text is looked through for whole words: its general
 * category is a letter, a mark, a number, a connector such as `_`, or a character that formats a
 * text and is not seen, such as a soft hyphen. The zero width space is of no word: it is there to
 * part two.
 */
export function isWordCharacter(code: number): boolean {
    READ.parts ??= Runs.line(WORD, 'part');
    return READ.parts.has(code);
}

/**
 * The small letter of `code`, where it is a capital that has one of a single character: `a` for
 * `A`, and nothing for `a`, for `1` and for a letter without case. It is Unicode's simple lowercase
 * mapping, but for a character that is small as others whatever stands around it: the capital `İ`
 * of Turkish is small as two characters, and so has none here.
 *
 * ```ts
 * smallLetter(0xc9); // 0xe9, É to é
 * smallLetter(0x130); // undefined, İ
 * ```
 */
export function smallLetter(code: number): number | undefined {
    READ.capitals ??= capitalsOf(SMALL_LETTERS);
    const run = READ.capitals[after(READ.capitals, code)];
    // The others of a run follow its first's small letter in order.
    return run !== undefined && run[0] <= code ? run[2] + code - run[0] : undefined;
}

/**
 * Each run of capitals of `written`, the table of small letters, its first and its last, with the
 * small letter of its first: a word of its line is the run, `first-last` or one alone, and after a
 * `=` that small letter. A word that is none is left out, which the tests of the table would show.
 */
export function capitalsOf(written: string): (readonly [number, number, number])[] {
    return wordsOf(written, 'small').flatMap((word) => {
        const at = word.indexOf('=');
        const run = runOf(word.slice(0, at));
        const letter = pointOf(word.slice(at + 1));
        return !word.includes('=') || run === undefined || letter === undefined
            ? []
            : [[run[0], run[1], letter] as const];
    });
}
