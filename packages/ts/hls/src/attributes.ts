// An attribute list split into its pairs, as RFC 8216 §4.2 writes one.
//
// A list is split at the commas outside quoted strings, so a quoted value holding a comma, or
// holding the letters `URI="`, is one value of one attribute. Nothing else in the grammar is
// loosened: a name is capitals, digits and `-`, no space stands anywhere, and the pairs are parted
// by single commas with none after the last. Two readers that loosen it differently read one
// playlist differently, and one of them is the player.

import { utf8 } from '@nightworksio/lunarlight-bytes';
import type { Range } from '@nightworksio/lunarlight-lines';

/** One pair of a list, as places in the bytes the list was read from. */
export interface Pair {
    /** The name. */
    readonly name: Range;
    /** The value, with its quotes where it is quoted. */
    readonly value: Range;
    /** Whether the value is quoted. */
    readonly quoted: boolean;
}

const QUOTE = 0x22;
const COMMA = 0x2c;
const EQUALS = 0x3d;

/** The bytes a name is written in: capitals, digits and `-`. */
const NAMING: ReadonlySet<number> = new Set(utf8('ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-'));

/** The bytes a value with no quotes may not hold, but for the comma that ends it. */
const UNQUOTABLE: ReadonlySet<number> = new Set(utf8('"\t '));

/**
 * The pairs of the list in `bytes` from `start` up to `end`; or, where it is not a list, the byte
 * where it stops being one.
 */
export function pairsIn(bytes: Uint8Array, start: number, end: number): Pair[] | number {
    const list = bytes.subarray(0, end);
    const pairs: Pair[] = [];
    let place = start;
    for (;;) {
        const named = place;
        while (NAMING.has(Number(list[place]))) {
            place += 1;
        }
        if (place === named || list[place] !== EQUALS) {
            return place;
        }
        const name: Range = [named, place];
        place += 1;
        const valued = place;
        const quoted = list[place] === QUOTE;
        if (quoted) {
            const close = list.indexOf(QUOTE, place + 1);
            if (close === -1) {
                return place;
            }
            place = close + 1;
        } else {
            while (place < end && list[place] !== COMMA) {
                if (UNQUOTABLE.has(Number(list[place]))) {
                    return place;
                }
                place += 1;
            }
            if (place === valued) {
                return place;
            }
        }
        pairs.push({ name, value: [valued, place], quoted });
        if (place === end) {
            return pairs;
        }
        if (list[place] !== COMMA || place + 1 === end) {
            return place;
        }
        place += 1;
    }
}
