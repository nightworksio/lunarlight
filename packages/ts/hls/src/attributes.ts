// An attribute list split into its pairs, as RFC 8216 §4.2 writes one.
//
// A list is split at the commas outside quoted strings, so a quoted value holding a comma, or
// holding the letters `URI="`, is one value of one attribute. Nothing else in the grammar is
// loosened: a name is capitals, digits and `-`, no space stands anywhere, and the pairs are parted
// by single commas with none after the last. Two readers that loosen it differently read one
// playlist differently, and one of them is the player.

import { utf8 } from '@nightworksio/lunarlight-shared';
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

/** Where a list stops being one: the byte that does not belong where it stands. */
interface Stop {
    readonly stop: number;
}

/** The end of the name that starts at `place`, which is `place` itself where none does. */
function nameEnd(list: Uint8Array, place: number): number {
    let at = place;
    while (NAMING.has(Number(list[at]))) {
        at += 1;
    }
    return at;
}

/**
 * The end of the value that starts at `place`, after its closing quote where it is quoted, and
 * before the comma or the `end` that ends it where it is not; or where the list stops being one.
 */
function valueEnd(list: Uint8Array, place: number, end: number): number | Stop {
    if (list[place] === QUOTE) {
        const close = list.indexOf(QUOTE, place + 1);
        return close === -1 ? { stop: place } : close + 1;
    }
    let at = place;
    while (at < end && list[at] !== COMMA) {
        if (UNQUOTABLE.has(Number(list[at]))) {
            return { stop: at };
        }
        at += 1;
    }
    return at === place ? { stop: at } : at;
}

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
        place = nameEnd(list, place);
        if (place === named || list[place] !== EQUALS) {
            return place;
        }
        const valued = place + 1;
        const ended = valueEnd(list, valued, end);
        if (typeof ended !== 'number') {
            return ended.stop;
        }
        pairs.push({
            name: [named, place],
            value: [valued, ended],
            quoted: list[valued] === QUOTE,
        });
        place = ended;
        if (place === end) {
            return pairs;
        }
        if (list[place] !== COMMA || place + 1 === end) {
            return place;
        }
        place += 1;
    }
}
