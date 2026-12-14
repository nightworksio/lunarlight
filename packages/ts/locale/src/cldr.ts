// What CLDR says of likely subtags, of the direction of scripts and of aliases, from `likely.txt`
// and `aliases.txt` in `data.ts`. They are read where they lie, and nothing in them is taken apart before it is asked
// for: each line is found once, when the module is loaded, a word among sorted `key=value` words
// by halving, comparing the keys' bytes, and a language of three letters by its bit in a bitmap.
import { ALIASES, LIKELY } from './data.ts';

/** How many characters a language of three letters has in the `languages` line. */
const WIDTH = 6;

/** How many bits are set in each hexadecimal digit, as a digit at its place. */
const ONES = '0112122312232334';

/** How many bits are set in a hexadecimal digit's value. */
function ones(digit: number): number {
    return Number(ONES.charAt(digit));
}

/** The words of the first line of `data` that is about `kind`, or none. */
export function line(data: string, kind: string): string {
    // A line feed before the first line makes every line start after one.
    const at = `\n${data}`.indexOf(`\n${kind} `);
    if (at < 0) {
        return '';
    }
    const start = at + kind.length + 1;
    // A line feed after the last line makes every line end at one.
    return data.slice(start, `${data}\n`.indexOf('\n', start));
}

/** Which of the languages of three letters are in {@link LANGUAGES}. */
export const BITMAP: string = line(LIKELY, 'languages-3');

/** The script and region of each language whose bit is set in {@link BITMAP}. */
export const LANGUAGES: string = line(LIKELY, 'languages');

/** What is likely for every other key. */
export const TAGS: string = line(LIKELY, 'tags');

/** The whole tags that are replaced. */
export const LEGACY: string = line(ALIASES, 'legacy');

/** The rules. */
export const RULES: string = line(ALIASES, 'rules');

/** The scripts written from right to left. */
export const RTL: readonly string[] = line(LIKELY, 'rtl').split(' ');

/** The language, script and region CLDR finds likely for a languageId. */
export interface Likely {
    /** `und` where CLDR knows the script but not the language. */
    readonly language: string;
    readonly script: string;
    readonly region: string;
}

/**
 * What CLDR finds likely for `key`: `und` or a language, with a script, a region or both, in the
 * case RFC 5646 recommends.
 */
export function likely(key: string): Likely | undefined {
    const found = three(key);
    if (found !== undefined) {
        return { language: key, script: found.slice(0, 4), region: found.slice(4) };
    }
    const tag = find(TAGS, key);
    if (tag === undefined) {
        return undefined;
    }
    // Every tag there has a language, a script and a region.
    const [language, script, region] = tag.split('-') as [string, string, string];
    return { language, script, region };
}

/** What replaces a whole tag that is no languageId, such as `i-klingon`, asked in lower case. */
export function legacy(tag: string): string | undefined {
    return find(LEGACY, tag);
}

/**
 * What replaces the subtags of a rule's type, a languageId in lower case such as `sh` or
 * `und-su`: one languageId, or for a region several, with commas between them.
 */
export function rule(type: string): string | undefined {
    return find(RULES, type);
}

/**
 * The value of `key` among `key=value` words with spaces between them, sorted by the bytes of
 * their keys: halving the words left, from the word in the middle of them.
 */
export function find(words: string, key: string): string | undefined {
    let low = 0;
    let high = words.length;
    while (low < high) {
        const middle = low + Math.floor((high - low) / 2);
        const start = words.lastIndexOf(' ', middle - 1) + 1;
        // A space after the last word makes every word end at one.
        const end = `${words} `.indexOf(' ', start);
        const word = words.slice(start, end);
        const equals = word.indexOf('=');
        const named = word.slice(0, equals);
        if (named < key) {
            low = end + 1;
        } else if (named > key) {
            high = start;
        } else {
            return word.slice(equals + 1);
        }
    }
    return undefined;
}

/**
 * The script and region of a language of three letters in lower case, when its bit is set in the
 * bitmap.
 *
 * The bitmap has one bit for each word of three letters, in alphabetical order, four to a
 * hexadecimal digit, the first in its highest bit. The `languages` line holds the script and the
 * region of each language whose bit is set, in the same order, so a language's are after those of
 * the languages whose bits are set before its own.
 */
export function three(language: string): string | undefined {
    if (!/^[a-z]{3}$/.test(language)) {
        return undefined;
    }
    let at = 0;
    for (const letter of language) {
        at = at * 26 + Number(letter.codePointAt(0)) - 97;
    }
    const digit = Math.floor(at / 4);
    const own = Number.parseInt(BITMAP.charAt(digit), 16);
    if ((own & (8 >> (at % 4))) === 0) {
        return undefined;
    }
    let before = ones(own >> (4 - (at % 4)));
    for (const each of BITMAP.slice(0, digit)) {
        before += ones(Number.parseInt(each, 16));
    }
    return LANGUAGES.slice(before * WIDTH, (before + 1) * WIDTH);
}
