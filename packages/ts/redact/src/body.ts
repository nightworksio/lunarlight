// The body of a private key whose end stands on a line with no beginning above it: the lines the end
// runs back over, and those a stream holds as an end still to come may.

import { type Line, type Open, FULL, RUN, keysIn, lineOf } from './block.ts';
import { isWithinLine, lines } from './breaks.ts';
import { type Range, back } from './scan.ts';

/**
 * The longest line, in bytes, that an end runs back over: eight times what PEM writes on one, which
 * leaves room for what a log writes before it. A longer line is no key's, and holding up to twice
 * `RUN` of them for an end still to come would hold megabytes for every stream.
 */
export const LONGEST_BODY_LINE = 512;

/**
 * Where the lines of `text` that are of the key that is `open` before it end: at the first that is
 * not one, or at the end of `text`. A key is read here as a reading does: the one that begins last
 * in a line is the one that goes on after it.
 */
export function afterKey(text: Uint8Array, open: Open): number {
    let key: Open | undefined = open;
    for (const [start, end] of lines(text, 0, text.length)) {
        const line = text.subarray(start, end);
        const read: Line | undefined = key && lineOf(line, key);
        if (read?.is !== 'within') {
            return start;
        }
        const begun = keysIn(line);
        key = begun.found.length > 0 ? begun.open : read.open;
    }
    return text.length;
}

/**
 * Where the body of a key begins whose lines end right above the line at `at`, read back from it as
 * far as `floor` and as `RUN` lines: at the last word of the first of them. `body` is where that word
 * is in a line that can be of one. The nearest may be of any length, as a key's last line is; the
 * others are full. Nothing where none is, as a word on a line of its own is no key.
 */
export function runStart(
    text: Uint8Array,
    floor: number,
    at: number,
    body: (line: Range) => Range | undefined,
): number | undefined {
    let first: number | undefined;
    let next = at;
    for (let taken = 0; taken < RUN; taken++) {
        const line = previous(text, floor, next);
        const word = body(line);
        if (!word) {
            break;
        }
        const isFull = word[1] - word[0] >= FULL;
        if (taken > 0 && !isFull) {
            break;
        }
        // The nearest line alone may be short, and a short one is no start.
        if (isFull) {
            first = line[0] + word[0];
        }
        next = line[0];
    }
    return first;
}

/**
 * The line before the one that starts at `at`, where it starts at `floor` or after it. Where `at` is
 * `floor`, that is an empty line at `floor`, which is of no body.
 */
export function previous(text: Uint8Array, floor: number, at: number): Range {
    // A Windows break is one.
    const isWindows = text[at - 1] === 0x0a && text[at - 2] === 0x0d;
    const end = Math.max(isWindows ? at - 2 : at - 1, floor);
    return [back(text, isWithinLine, end, floor), end];
}
