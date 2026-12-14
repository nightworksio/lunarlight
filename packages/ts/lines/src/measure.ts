// How long a whole text is, as a limit counts it.

import { byteLength, longerThan } from '@nightworksio/lunarlight-bytes';

/**
 * What a limit on a text's length counts, as each system that sets one picks its own.
 *
 * - `bytes`: bytes of UTF-8, as a store's field and a request's body count.
 * - `utf16`: UTF-16 code units, as JavaScript's `length` counts, and an API written in it.
 * - `chars`: code points, Unicode scalar values, as a database's `char_length` and Python count.
 * - `graphemes`: Unicode's extended grapheme clusters, what a reader sees as one character: an
 *   accent with its letter, a flag, a family joined into one picture. Known only from the
 *   characters around it, so no column is counted in them.
 *
 * A text is held to a limit in the unit the limit is set in, or a text that fits one is refused by
 * the next: `e` and an accent are two code points and one grapheme, and a family of four is eleven
 * UTF-16 code units and one grapheme.
 */
export type Measure = 'bytes' | 'utf16' | 'chars' | 'graphemes';

/** Every measure, in the order the Rust crate lists them. */
export const MEASURES: readonly Measure[] = Object.freeze(['bytes', 'utf16', 'chars', 'graphemes']);

/**
 * Where a text's graphemes end, as Unicode's extended grapheme clusters end: what a segmenter
 * divides a text into where it is not asked for words or sentences, in every locale alike.
 */
const GRAPHEMES = new Intl.Segmenter();

/** The parts of `text` that `measure` counts, one after another. */
function parts(measure: Measure, text: string): Iterable<unknown> {
    return measure === 'chars' ? text : GRAPHEMES.segment(text);
}

/** How many of `items` there are. */
function countOf(items: Iterable<unknown>): number {
    const iterator = items[Symbol.iterator]();
    let count = 0;
    while (iterator.next().done !== true) {
        count++;
    }
    return count;
}

/**
 * Whether there are no more of `items` than `most`, taken no further than one past it, so a long
 * text is refused for what it costs to count to the limit.
 */
function within(items: Iterable<unknown>, most: number): boolean {
    const iterator = items[Symbol.iterator]();
    for (let left = most; left >= 0; left--) {
        if (iterator.next().done === true) {
            return true;
        }
    }
    return false;
}

/**
 * How long `text` is in `measure`. A half of a character, which a string of JavaScript may hold and
 * UTF-8 cannot, is counted as the U+FFFD that UTF-8 holds in its place.
 */
export function measured(text: string, measure: Measure): number {
    switch (measure) {
        case 'bytes':
            return byteLength(text);
        case 'utf16':
            return text.length;
        default:
            return countOf(parts(measure, text));
    }
}

/**
 * Whether `text` is no longer than `most` in `measure`. It stops counting once it passes `most`, so
 * a long text is refused for what it costs to count to the limit.
 */
export function fits(text: string, measure: Measure, most: number): boolean {
    switch (measure) {
        case 'bytes':
            return !longerThan(text, most);
        case 'utf16':
            return text.length <= most;
        default:
            return within(parts(measure, text), most);
    }
}
