// What a plain scalar is to a reader of YAML 1.1, beyond what the core schema of YAML 1.2 reads.
//
// The types and their forms are those of <https://yaml.org/type/>. Its readers differ on some:
// whether a word may mix its cases, whether a number in base 60 may start with `0`, whether an
// exponent needs its sign, whether a date alone may leave out a `0`. What any of them takes for more
// than text is taken here, since what asks quotes a text that is, and quotes make it the same text
// to them all.

import { lower } from '@nightworksio/lunarlight-shared';

/**
 * The words of a boolean, in small letters: the definition lists each with a capital first and in
 * capitals too, and some readers take any mix. Then the merge key, and the key of a mapping's
 * default value.
 */
const WORDS: ReadonlySet<string> = new Set([
    'y',
    'yes',
    'n',
    'no',
    'on',
    'off',
    'true',
    'false',
    '<<',
    '=',
]);

/**
 * A date, then a time of day, whose `:` some readers do not ask, then its zone, which may be left
 * out: each part is read after the one before, as the whole of the text. Each is the source of a
 * part of one expression, and none an expression of its own, which would look for its part
 * anywhere in a text.
 */
const DATE = String.raw`\d{4}-\d\d?-\d\d?`;
const TIME = String.raw`(?:[Tt]|[ \t]+)\d\d?:\d\d:\d\d(?:\.\d*)?[ \t]*`;
const ZONE = String.raw`Z|[-+](?:\d{1,4}|\d\d?:(?:\d\d)?)`;

const FORMS: readonly RegExp[] = [
    // An integer in base 2 or 16.
    /^[-+]?0(?:b[01_]+|x[\da-fA-F_]+)$/u,
    // An integer in base 10, or 8 after a `0`, which some readers take with a `,` for a `_`.
    /^[-+]?\d[\d_,]*$/u,
    // A float, whose digits past the first point may hold any points more.
    /^[-+]?(?:\d[\d_,]*)?\.[\d._]*(?:[eE][-+]?\d+)?$/u,
    // A date, or a date and a time of day with a zone or none.
    new RegExp(`^${DATE}(?:${TIME}(?:${ZONE})?)?$`),
];

/**
 * Whether a reader of YAML 1.1 takes the plain scalar `text`, which the core schema reads as text,
 * for anything else.
 */
export function typed(text: string): boolean {
    return WORDS.has(lower(text)) || FORMS.some((form) => form.test(text)) || sixty(text);
}

/**
 * Whether `text` is a number in base 60: an integer, then each digit of base 60, `0` to `59`, after
 * a `:`, and a fraction or none, as `1:30` and `1:30.5` are. The digits are read one by one rather
 * than by a repeated group, which would take a frame of the stack for each.
 */
function sixty(text: string): boolean {
    const parts = /^[-+]?\d[\d_,]*:([\d:]*)(?:\.[\d_]*)?$/u.exec(text)?.[1];
    return parts?.split(':').every((part) => /^[0-5]?\d$/u.test(part)) ?? false;
}
