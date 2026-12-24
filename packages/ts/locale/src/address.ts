// The words a language addresses its reader with, formally and informally, and where a text has
// them, from `address.txt` and `word.txt` in `data.ts`.
//
// Many languages have two ways to say `you`: German `Sie` and `du`, French `vous` and `tu`. The
// words that tell them apart are a closed class of each grammar, its pronouns of address and their
// possessives. A verb's ending tells it too, and is not looked at: that takes a grammar, and this
// is a list.
import { widthOf } from '@nightworksio/lunarlight-bytes';

import { find, likely, line } from './cldr.ts';
import { ADDRESS, WORD } from './data.ts';

/** Each language that addresses every reader one way. */
const ONE_WAY: readonly string[] = line(ADDRESS, 'one-way').split(' ');

/** The characters after which a sentence starts, besides a line feed. */
const ENDS: string = line(ADDRESS, 'ends');

/**
 * `capital=small` for each capital of a letter that a word found in any case has, sorted by the
 * capitals' bytes. None is past U+D7FF, so their bytes order them as `<` does.
 */
const LOWER: string = line(WORD, 'lower');

/**
 * The characters of a word, as ranges in order: `first-last`, each six hexadecimal digits, with a
 * space between two ranges.
 */
const RANGES: string = line(WORD, 'word');

/** How many digits a character is written in. */
const DIGITS = 6;

/** Where the last character of a range is written in it, after the first and a `-`. */
const LAST = DIGITS + 1;

/** How many characters a range takes, with the space after it. */
const RANGE = LAST + DIGITS + 1;

/** Which way a word addresses its reader: with distance, as German `Sie`, or as a friend. */
export type Address = 'formal' | 'informal';

/** A word that addresses a reader one way, and how it is found in a text. */
export interface AddressWord {
    /** The word as the data holds it: composed (NFC), and in small letters unless it is exact. */
    readonly word: string;
    /** Which way it addresses the reader. */
    readonly address: Address;
    /**
     * Whether it is found only as it is written, capitals and all. German `Sie` is: `sie` is "she"
     * and "they". Any other word is found in any case.
     */
    readonly exact: boolean;
    /**
     * Whether the word also means something that addresses nobody this way, wherever it stands:
     * French `vous` speaks to several readers as well as politely to one.
     */
    readonly ambiguous: boolean;
    /**
     * Whether the word is ambiguous where a sentence starts, and only there: its capital is what
     * tells it apart, and the first word of a sentence has one whatever it is.
     */
    readonly ambiguousAtStart: boolean;
}

/** A word of a text that addresses its reader, and where it is. */
export interface AddressMark {
    /** The word that was found, as the data holds it: `du` for `Du`. */
    readonly word: AddressWord;
    /** Which way the word addresses the reader. */
    readonly address: Address;
    /**
     * Whether this may be something else than a reader addressed this way: the word is ambiguous,
     * or it is so where a sentence starts and one starts here.
     */
    readonly ambiguous: boolean;
    /**
     * Where the word starts, in bytes of the text's UTF-8, as every implementation counts: the
     * word is `new TextEncoder().encode(text).subarray(start, end)`.
     */
    readonly start: number;
    /** Where the word ends, in bytes of the text's UTF-8, itself not included. */
    readonly end: number;
    /** Where the word starts in the text as a string indexes it, in units of UTF-16. */
    readonly index: number;
    /** How many units of UTF-16 the word takes: it is `text.slice(index, index + length)`. */
    readonly length: number;
}

/**
 * What is known of how a language addresses its reader: its words, that it has one way only, as
 * English has with `you`, or nothing. `unknown` says no list is held, and nothing of the language:
 * Swedish has `du` and `ni`, and no list here.
 */
export type Addressing = AddressWords | 'one_way' | 'unknown';

/** The words a language addresses its reader with, formally and informally. */
export class AddressWords {
    /** Every word, the formal ones first, and a region's after its language's. */
    readonly words: readonly AddressWord[];

    /** @internal */
    constructor(words: readonly AddressWord[]) {
        this.words = words;
    }

    /**
     * Each word of `text` that addresses its reader, in the order of the text. No two overlap, and
     * nothing is said of what they add up to: which marks count, and what a text with both kinds
     * is, is the caller's to decide.
     *
     * A word is found whole. A character is of a word where Unicode calls it a letter, a mark, a
     * number or a connector such as `_`, or where it formats a text without being seen, as a soft
     * hyphen does; a zero width space is none. So `du` is not found in `durch`, and is found in
     * `Hast du's` and in `kannst-du`, since an apostrophe and a hyphen are of no word.
     *
     * A word is found in any case unless it is exact. A sentence starts at the start of the text,
     * and after `.`, `!`, `?`, `…`, `:` or a line feed, until the next word: an abbreviation's
     * full stop starts one too, which makes a mark ambiguous and never sure.
     *
     * The text is not normalized, and the words are composed (NFC), so a decomposed `tú` is not
     * found, nor found as `tu`: its accent is a mark, and so of the word. Compose a text with
     * `text.normalize('NFC')` first, and take its placeholders out, since `{du}` is a word here.
     *
     * A half of a surrogate pair is of no word, and counts the three bytes it is written in.
     */
    marks(text: string): AddressMark[] {
        const marks: AddressMark[] = [];
        // Whether the character before is of a word, and whether a sentence starts: nothing of a
        // word has been read since its start.
        let inside = false;
        let starting = true;
        let index = 0;
        let start = 0;
        for (const character of text) {
            const ofWord = isWord(character);
            if (ofWord && !inside) {
                // No text is found as two of a language's words, which the generator of the data
                // holds, so the first is the only one.
                for (const word of this.words) {
                    const found = lengthOf(word, text, index);
                    if (found !== undefined) {
                        marks.push({
                            word,
                            address: word.address,
                            ambiguous: word.ambiguous || (word.ambiguousAtStart && starting),
                            start,
                            end: start + found.bytes,
                            index,
                            length: found.units,
                        });
                        break;
                    }
                }
            }
            starting = !ofWord && (starting || character === '\n' || ENDS.includes(character));
            inside = ofWord;
            index += character.length;
            start += widthOf(pointOf(character));
        }
        return marks;
    }
}

/**
 * What is known of how the language of a canonical tag addresses its reader, from its `language`,
 * its `region` and its `script`.
 *
 * The words are the language's, and where the data has words for the region, those as well. A tag
 * without a region is not given the likely one. The words are in the script the language is likely
 * written in, so a tag that names another script is unknown.
 */
export function addressingOf(
    language: string | undefined,
    script: string | undefined,
    region: string | undefined,
): Addressing {
    if (language === undefined) {
        return 'unknown';
    }
    if (ONE_WAY.includes(language)) {
        return 'one_way';
    }
    // No line is of a language and nothing after its hyphen, so a tag without a region has no
    // words of one.
    const keys = [language, `${language}-${region ?? ''}`];
    const words = (['formal', 'informal'] as const).flatMap((address) =>
        keys.flatMap((key) => read(address, line(ADDRESS, `${address}-${key}`))),
    );
    const written = script === undefined || likely(language)?.script === script;
    return words.length > 0 && written ? new AddressWords(words) : 'unknown';
}

/** The words of a line of the data: each its text, and after a `/` the letters that mark it. */
function read(address: Address, words: string): AddressWord[] {
    return words
        .split(' ')
        .filter((written) => written !== '')
        .map((written) => {
            // A slash after the word makes every word end at one.
            const slash = `${written}/`.indexOf('/');
            const marks = written.slice(slash);
            return {
                word: written.slice(0, slash),
                address,
                exact: marks.includes('x'),
                ambiguous: marks.includes('a'),
                ambiguousAtStart: marks.includes('s'),
            };
        });
}

/**
 * How many bytes of UTF-8 and units of UTF-16 `word` takes at `index` of `text`, where the text
 * has it there and it ends where a word of the text does.
 *
 * A character of the text is the word's where it is the same, or, for a word found in any case,
 * where its small letter is.
 */
function lengthOf(
    word: AddressWord,
    text: string,
    index: number,
): { bytes: number; units: number } | undefined {
    let end = index;
    let bytes = 0;
    // Whether the word ends in a character of a word, as all but French `t'` do. A word of no
    // characters ends in nothing, and is found nowhere.
    let open = true;
    for (const wanted of word.word) {
        // Past the end of the text it is no character, which is no word's.
        const found = characterAt(text, end);
        if (found !== wanted && (word.exact || lower(found) !== wanted)) {
            return undefined;
        }
        end += found.length;
        bytes += widthOf(pointOf(found));
        open = isWord(wanted);
    }
    // Such a word is whole where no character of a word follows it: `du` is not the start of
    // `durch`.
    if (open && isWord(characterAt(text, end))) {
        return undefined;
    }
    return { bytes, units: end - index };
}

/** The character of `text` that starts at `index`, or no character at its end. */
function characterAt(text: string, index: number): string {
    const point = text.codePointAt(index);
    return point === undefined ? '' : String.fromCodePoint(point);
}

/** The code point of a character, and of none that of U+0000, which is of no word. */
function pointOf(character: string): number {
    return character.codePointAt(0) ?? 0;
}

/**
 * The small letter of `character`, where it is a capital of a letter that a word found in any case
 * has.
 */
export function lower(character: string): string | undefined {
    return find(LOWER, character);
}

/**
 * Whether `character` is of a word: in one of the {@link RANGES}.
 *
 * The ranges are in order, so those that start at or before the character are the first so many,
 * and how many is found by halving. The character is of a word where the last of them reaches it.
 */
export function isWord(character: string): boolean {
    const point = pointOf(character);
    // The ranges before `low` start at or before the character, and those from `high` after it.
    // There are fewer ranges than characters they are written in, and what is read past the last
    // one is no number, which is at or before nothing.
    let low = 0;
    let high = RANGES.length;
    while (low < high) {
        const middle = low + Math.floor((high - low) / 2);
        if (bound(middle, 0) <= point) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return point <= bound(low - 1, LAST);
}

/**
 * The character written `at` so many places into the range of `index`, the first being 0. Before
 * the first range and past the last it is no number, which nothing is at, before or after.
 */
function bound(index: number, at: number): number {
    const start = index * RANGE + at;
    // `substring` reads a place before the text as its start, so nothing is read from there.
    return Number.parseInt(RANGES.substring(start, start + DIGITS), 16);
}
