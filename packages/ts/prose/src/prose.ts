// Whether a text is prose or a token.

import { trimmedWhite, widthOf } from '@nightworksio/lunarlight-shared';

import { isEmail, isUrl } from './address.ts';
import { isCssClasses } from './classes.ts';
import { type Style, style } from './identifier.ts';
import { isMime } from './mime.ts';
import { isColor } from './color.ts';
import { isNumber } from './number.ts';
import { isPath } from './path.ts';
import { type PatternKind, pattern } from './pattern.ts';
import { isRegex } from './regex.ts';
import { isLetter, isSymbol, spaceParted } from './written.ts';

/**
 * How many bytes of a text's UTF-8 are read: 16 KiB.
 *
 * A label, a sentence or a token is far shorter, and what a longer text is shows in its first
 * part. The bound is what keeps the cost of a hostile text in proportion to this number and not to
 * its length.
 */
export const READ = 16_384;

/** The name of each kind, as the vectors and a configuration write it, in the crate's order. */
export const KINDS = [
    'prose',
    'url',
    'email',
    'path',
    'identifier',
    'css_classes',
    'number',
    'color',
    'pattern',
    'mime',
    'regex',
    'symbol',
    'blank',
    'other',
] as const;

/** The name of a kind. */
export type KindName = (typeof KINDS)[number];

/** The name of each style of identifier, in the crate's order. */
export const STYLES: readonly Style[] = [
    'snake',
    'screaming',
    'kebab',
    'camel',
    'pascal',
    'dotted',
];

/** The name of each kind of pattern, in the crate's order. */
export const PATTERN_KINDS: readonly PatternKind[] = ['date', 'printf'];

/**
 * What a text is, by its name:
 *
 * - `prose`: text written for a person, which is no token and meets the {@link Thresholds};
 * - `url`: an absolute URL, or one that starts at its host, `//host/path`;
 * - `email`: an email address;
 * - `path`: a path of a file system, `/a/b`, `./x`, `C:\x`, `a/b.ext`;
 * - `identifier`: a name of code, with the `style` it is written in;
 * - `css_classes`: the class names of a style sheet, `btn btn-primary`;
 * - `number`: a number, with its sign, its exponent and its unit, `-1,5`, `50%`, `12 px`, `1e10`;
 *   or one of code in another base, `0xFF`;
 * - `color`: a colour in hex, as a style sheet writes one, `#fff`, `#ffffff80`;
 * - `pattern`: a pattern a value is written by, with what the `pattern` writes;
 * - `mime`: a media type, `text/html; charset=utf-8`;
 * - `regex`: a regular expression, `/^a+$/i` or `^\d{4}$`;
 * - `symbol`: marks alone, no letter and no digit;
 * - `blank`: nothing, or white space alone;
 * - `other`: no token, and too little to call prose, `x`. The reader is not sure.
 */
export type Kind =
    | { readonly name: Exclude<KindName, 'identifier' | 'pattern'> }
    | { readonly name: 'identifier'; readonly style: Style }
    | { readonly name: 'pattern'; readonly pattern: PatternKind };

/**
 * How much of a text that is no token makes it prose. Each is a least: a text is prose where it
 * meets all three, and `other` where it misses one. They are asked only of a text that fits no
 * other kind, so none of them makes a URL prose.
 */
export interface Thresholds {
    /** The fewest letters, of any script. */
    readonly leastLetters: number;
    /** The fewest words: runs of characters between white space that hold a letter. */
    readonly leastWords: number;
    /**
     * The least share of the characters that are letters, from 0 to 1, white space left out of
     * the count. A share that is not a number is met by no text.
     */
    readonly leastLetterShare: number;
}

/**
 * The thresholds a reader starts with. Two letters, one word, and half the characters letters: a
 * label of one word is prose, and one letter or a run of digits and marks with a letter in it is
 * not.
 */
export const THRESHOLDS: Thresholds = { leastLetters: 2, leastWords: 1, leastLetterShare: 0.5 };

/**
 * The first {@link READ} bytes of `text`, without the character the bound falls inside of. No
 * more of the text is read than that.
 */
function head(text: string): string {
    let [end, bytes] = [0, 0];
    for (const character of text) {
        bytes += widthOf(Number(character.codePointAt(0)));
        if (bytes > READ) {
            break;
        }
        end += character.length;
    }
    return text.slice(0, end);
}

/**
 * Whether `text`, which is no token, has enough letters and words to be called prose.
 *
 * A word is a run of characters between white space that holds a letter, so `don't` and
 * `well-known` are one word each, and a script written without spaces counts one word for each
 * run. The share of letters is taken of the characters that are not white space, so that neither
 * a long sentence nor a padded one is favoured.
 */
function isProse(text: string, thresholds: Thresholds): boolean {
    let [letters, visible, words] = [0, 0, 0];
    for (const word of spaceParted(text)) {
        const characters = Array.from(word);
        const lettered = characters.filter((character) => isLetter(character)).length;
        visible += characters.length;
        letters += lettered;
        words += lettered > 0 ? 1 : 0;
    }
    return (
        letters >= thresholds.leastLetters &&
        words >= thresholds.leastWords &&
        letters >= thresholds.leastLetterShare * visible
    );
}

/**
 * What `text` is: the first kind it fits, in this order.
 *
 * 1. `blank`: nothing, or white space alone.
 * 2. `url`: an absolute URL, or `//host/…`.
 * 3. `email`: an address.
 * 4. `mime`: a media type whose type IANA registers, so `image/logo.png` is one and
 *    `src/logo.png` is a path.
 * 5. `path`: so `/usr/bin/` is a path and no regular expression.
 * 6. `number`.
 * 7. `color`.
 * 8. `pattern`: printf's before a date's.
 * 9. `regex`.
 * 10. `css_classes`: so `btn-a btn-b` is class names, and `btn-a` alone is an identifier.
 * 11. `identifier`: two words or more, or one word with an underscore before or after it, so `Save`
 *     is none and `_private` is one.
 * 12. `symbol`: no letter and no digit.
 * 13. `prose`, where the text meets the thresholds: {@link THRESHOLDS}, with those `thresholds`
 *     sets.
 * 14. `other`.
 *
 * White space around the text is not part of it, and only its first {@link READ} bytes are read.
 * It answers as the Rust crate does. The letters of a script are those of the Unicode the runtime
 * carries, so a character a later Unicode adds is a letter once the runtime knows it.
 *
 * ```ts
 * kind('Save changes'); // { name: 'prose' }
 * kind('user_id'); // { name: 'identifier', style: 'snake' }
 * kind('yyyy-MM-dd'); // { name: 'pattern', pattern: 'date' }
 * kind('Save', { leastWords: 2 }); // { name: 'other' }
 * ```
 */
export function kind(text: string, thresholds: Partial<Thresholds> = {}): Kind {
    const read = trimmedWhite(head(text));
    if (read === '') {
        return { name: 'blank' };
    }
    if (isUrl(read)) {
        return { name: 'url' };
    }
    if (isEmail(read)) {
        return { name: 'email' };
    }
    if (isMime(read)) {
        return { name: 'mime' };
    }
    if (isPath(read)) {
        return { name: 'path' };
    }
    if (isNumber(read)) {
        return { name: 'number' };
    }
    if (isColor(read)) {
        return { name: 'color' };
    }
    const written = pattern(read);
    if (written !== undefined) {
        return { name: 'pattern', pattern: written };
    }
    if (isRegex(read)) {
        return { name: 'regex' };
    }
    if (isCssClasses(read)) {
        return { name: 'css_classes' };
    }
    const styled = style(read);
    if (styled !== undefined) {
        return { name: 'identifier', style: styled };
    }
    if (isSymbol(read)) {
        return { name: 'symbol' };
    }
    return { name: isProse(read, { ...THRESHOLDS, ...thresholds }) ? 'prose' : 'other' };
}
