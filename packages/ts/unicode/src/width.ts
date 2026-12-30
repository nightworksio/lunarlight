// How many columns of a terminal a text takes, by one table.
//
// A terminal draws an ideograph and most emoji in two columns, a mark over the character before it,
// and everything else in one. No standard says what every terminal does: UAX #11's
// `East_Asian_Width` says which characters are wide, and what a terminal makes of several
// characters joined into one is its own. So where two terminals differ, the larger of the two is
// counted here, and a text held to a width by it never passes the edge.

import { WIDTH } from './data.ts';
import { clusters } from './grapheme.ts';
import { Kinds } from './runs.ts';

/** Each line of the table, by its name, with the columns its characters take; any other, one. */
const LINES: readonly (readonly [string, number])[] = [
    ['none', 0],
    ['wide', 2],
];

/** The variation selector that has the character before it drawn as an emoji, two columns wide. */
const EMOJI = '\ufe0f';

/** The table once it is read, the first time a character is asked of it. */
const READ: { kinds?: Kinds<number> } = {};

/** How many columns the character `code` takes alone, by the table. */
function columnsOf(code: number): number {
    READ.kinds ??= Kinds.lines(WIDTH, LINES);
    return READ.kinds.of(code) ?? 1;
}

/**
 * How many columns of a terminal `text` takes, on one line.
 *
 * An ideograph, a syllable of Hangul and an emoji take two, a combining mark and a format character
 * none, and any other character one. A character of ambiguous width, such as `…`, takes one, as it
 * does outside the old encodings of East Asia. The characters of one grapheme cluster are counted
 * each, so a family of emoji joined into one is as wide as its members, as a terminal that does not
 * join them draws it.
 *
 * A control character is counted as one column, and what a terminal does with it no count says: a
 * text from elsewhere is written as `@nightworksio/lunarlight-shown` writes it first, which leaves
 * none in it.
 *
 * ```ts
 * columns('cafe\u0301'); // 4
 * columns('名前'); // 4
 * columns('\u2764\ufe0f'); // 2
 * ```
 */
export function columns(text: string): number {
    let sum = 0;
    for (const cluster of clusters(text)) {
        let each = 0;
        for (const character of cluster) {
            each += columnsOf(Number(character.codePointAt(0)));
        }
        sum += cluster.includes(EMOJI) ? Math.max(each, 2) : each;
    }
    return sum;
}
