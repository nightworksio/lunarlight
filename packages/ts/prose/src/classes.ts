// The class names of a style sheet, as an element lists them.

import { DIGITS, LOWER, among, holdsAny, spaceParted } from './written.ts';

/** The marks that tell a class name from a word: `btn-primary`, `nav__item`, `hover:underline`. */
export const CLASS_MARKS = '-_:';

/** The marks a class name takes before a digit: `w-1/2`, `mt-0.5`. */
const DIGIT_MARKS = '/.';

/**
 * Whether `text` is class names with white space between them.
 *
 * Each word is lower-case letters, digits and marks, from a letter or a hyphen to a letter or a
 * digit. A list of words like that is still a lower-case sentence, so half of them or more hold
 * one of {@link CLASS_MARKS}: `btn btn-primary` is class names and `save changes` is not. One word
 * alone is a class name only with a colon in it, `hover:underline`; without one it is an
 * identifier or a word.
 *
 * A lower-case phrase with as many hyphenated words is read as class names too,
 * `sign-in required`: nothing but a dictionary tells them apart.
 */
export function isCssClasses(text: string): boolean {
    const words = spaceParted(text);
    if (!words.every(isClass)) {
        return false;
    }
    if (words.length === 1) {
        return text.includes(':');
    }
    const marked = words.filter((word) => holdsAny(CLASS_MARKS, word)).length;
    return words.length > 0 && marked * 2 >= words.length;
}

/**
 * Whether `word` is written as a class name is: lower-case letters, digits and marks, from a
 * letter or a hyphen to a letter or a digit.
 *
 * A colon stands before a letter or a hyphen, as the one after a variant does, and a slash or a
 * dot before a digit. That is what keeps the address in `see https://example.com` from being a
 * class name.
 */
function isClass(word: string): boolean {
    // A character beyond ASCII fits nothing here, so the place of each one before it is its code
    // unit's too.
    const fits = Array.from(word).every((unit, at) => {
        const next = word[at + 1];
        if (unit === ':') {
            return among(`${LOWER}-`, next);
        }
        return DIGIT_MARKS.includes(unit)
            ? among(DIGITS, next)
            : `${LOWER}${DIGITS}-_`.includes(unit);
    });
    return (
        fits &&
        among(`${LOWER}-`, word[0]) &&
        among(LOWER + DIGITS, word.at(-1)) &&
        holdsAny(LOWER, word)
    );
}
