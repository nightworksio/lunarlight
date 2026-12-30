// How long a whole text is, as a limit counts it, and a text shortened to one.

import { byteLength, longerThan, trimmedWhiteEnd } from '@nightworksio/lunarlight-shared';
import { clusters } from '@nightworksio/lunarlight-unicode';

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
 * The parts of `text` that `measure` counts, one after another. A grapheme ends where Unicode's
 * extended grapheme cluster ends, by `unicode`'s tables at the crate's version of Unicode, where
 * `Intl.Segmenter` would cut by the Unicode of the runtime's ICU and its default locale.
 */
function parts(measure: Measure, text: string): Iterable<unknown> {
    return measure === 'chars' ? text : clusters(text);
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

/**
 * `text` within `most` in `measure`: as it is where it fits, and otherwise cut between graphemes
 * with `ellipsis` after what is kept, to say that more was cut off, the ellipsis counted in `most`.
 *
 * A cut between graphemes never takes an accent from its letter or a person from a family joined
 * into one picture. White space before the cut is left out, as Rust's `trim_end` takes it, so a
 * text cut after a word ends at the word. Nothing where the ellipsis alone is longer than `most`,
 * or where no grapheme but white space fits beside it: what is shown in its place is the caller's
 * to choose.
 */
export function shortened(
    text: string,
    measure: Measure,
    most: number,
    ellipsis: string,
): string | undefined {
    if (fits(text, measure, most)) {
        return text;
    }
    // Below nothing where the ellipsis is longer than `most`, and every grapheme is at least one.
    const room = most - measured(ellipsis, measure);
    const cut = trimmedWhiteEnd(graphemesWithin(text, room, (piece) => measured(piece, measure)));
    return cut === '' ? undefined : cut + ellipsis;
}

/**
 * The longest start of `text` made of whole graphemes whose lengths, as `count` tells each, add up
 * to at most `room`: where a text is cut to fit a limit, so that no accent is taken from its letter
 * and no family of people is broken into its members. `count` is how the limit counts a piece: a
 * {@link Measure}, as {@link shortened} counts, or the caller's own, such as the bytes a piece takes
 * once it is escaped into JSON.
 */
export function graphemesWithin(
    text: string,
    room: number,
    count: (piece: string) => number,
): string {
    let kept = 0;
    let end = 0;
    for (const cluster of clusters(text)) {
        kept += count(cluster);
        if (kept > room) {
            break;
        }
        end += cluster.length;
    }
    return text.slice(0, end);
}
