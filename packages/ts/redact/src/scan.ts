// Looking along a line, in time that grows with the line and no faster.
//
// A line is untrusted input, and a rule that looks ahead from every place it could start reads
// a line of nothing but such places once for each of them. So whatever reads keys keeps to this:
//
// - a look back ends at the separator before it, so no two overlap;
// - a look ahead that may answer "no value" ends where another start cannot be, or after `LOOK`
//   bytes;
// - what is longer than that is a value. It is read to its end and removed, and nothing starts
//   within it again.
//
// Every look goes through one of these functions, which is what lets a test count them. Each
// takes the places in a text where it begins, and answers the place where it ended.

import { type Like, anyOf, has } from './bytes.ts';

/** Where a part of a text starts and ends. */
export type Range = readonly [start: number, end: number];

/**
 * The furthest a look may go and still find no value. No word, placeholder or note about a value
 * is as long.
 */
export const LOOK = 128;

const isBackslash = anyOf('\\');
const isQuote = anyOf('"\'');
const opens = anyOf('[{');
const closes = anyOf(']}');

/** Where the bytes from `from` on that are `like` that end. */
export function run(text: Uint8Array, like: Like, from: number, to: number = text.length): number {
    let at = from;
    while (at < to && like(text[at])) {
        at++;
    }
    return at;
}

/** Where the bytes before `to` that are `like` that begin. */
export function back(text: Uint8Array, like: Like, to: number, from = 0): number {
    // Where `to` is before `from`, nothing is between them, and it is where they begin.
    const start = Math.min(from, to);
    return start + text.subarray(start, to).findLastIndex((byte) => !like(byte)) + 1;
}

/**
 * Where the first of `sorted` is that `holds`, which holds for each after it too, or how many there
 * are where it holds for none. It is halved to, so that a line of many places is not one walk over
 * them for each.
 */
export function firstOf<T>(sorted: readonly T[], holds: (one: T) => boolean): number {
    let low = 0;
    let high = sorted.length;
    while (low < high) {
        const middle = Math.floor((low + high) / 2);
        const [isPast] = sorted.slice(middle, middle + 1).map(holds);
        if (isPast === true) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    return low;
}

/** As much from `from` on as a pattern may look at. */
export function window(text: Uint8Array, from: number): Uint8Array {
    return text.subarray(from, from + LOOK);
}

/**
 * What is between the quotes that `from` is the first of, or after it where no other follows.
 *
 * In JSON within a string every quote has backslashes before it, and one that is part of a value
 * has more, at any depth. So the first quote says what the others are measured by.
 */
export function quoted(text: Uint8Array, from: number): Range | undefined {
    const first = run(text, isBackslash, from);
    const quote = text[first];
    if (!isQuote(quote)) {
        return undefined;
    }
    const level = first - from;
    const start = first + 1;
    let escapes = 0;
    let end = text.length;
    for (const [offset, byte] of text.subarray(start).entries()) {
        const at = start + offset;
        if (isBackslash(byte)) {
            escapes++;
        } else if (byte === quote && surrounds(escapes, level)) {
            end = at - Math.min(escapes, level);
            break;
        } else {
            escapes = 0;
        }
    }
    return end > start ? [start, end] : undefined;
}

/**
 * Whether a quote with `escapes` before it is one of those that stand around a value at `level`,
 * or around the string that value is written in.
 */
function surrounds(escapes: number, level: number): boolean {
    // Fewer than `level` are the escapes of what the value is in, and count as none of its own.
    return Math.max(escapes - level, 0) % (2 * (level + 1)) === 0;
}

/**
 * Where the list or the object ends that starts at `from`, or the text where it does not, and
 * whether its bracket closes it there. Where the string it is written in ends first, or the text
 * does, it does not.
 *
 * One look at each byte and two numbers to remember, so how deep it goes costs nothing. A bracket
 * in a string does not count.
 *
 * `level` is how many escapes the quotes of the strings in it have, as the quote of its key says.
 * Where nothing says, the first quote does, but a list that does not close before the string around
 * it does has none, and the quote that ends that string would be taken for one.
 */
export function balanced(
    text: Uint8Array,
    from: number,
    level?: number,
): readonly [number, boolean] {
    const reading: Reading = { depth: 0, escapes: 0, level, within: undefined };
    for (const [offset, byte] of text.subarray(from).entries()) {
        const at = from + offset;
        if (isBackslash(byte)) {
            reading.escapes++;
            continue;
        }
        const quote = isQuote(byte);
        const end = quote ? atQuote(text, at, reading) : atBracket(at, byte, reading);
        if (end !== undefined) {
            return [end, !quote];
        }
        reading.escapes = 0;
    }
    return [text.length, false];
}

/** What {@link balanced} remembers as it reads. */
interface Reading {
    /** How many lists and objects are open. */
    depth: number;
    /** How many backslashes are right before this byte. */
    escapes: number;
    /** How many escapes the quotes around the first string have: those of what it is in. */
    level: number | undefined;
    /** The quote the string that is open began with, if one is. */
    within: number | undefined;
}

/** Reads the quote at `at`. Where the string that all of it is in ends there, that end. */
function atQuote(text: Uint8Array, at: number, reading: Reading): number | undefined {
    const quote = text[at];
    if (reading.within !== undefined && reading.within !== quote) {
        return undefined;
    }
    reading.level ??= reading.escapes;
    if (has(text, '"', at) && reading.escapes < reading.level) {
        // The string that all of this is in ends here.
        return at - reading.escapes;
    }
    if (reading.escapes >= reading.level && surrounds(reading.escapes, reading.level)) {
        reading.within = reading.within === undefined ? quote : undefined;
    }
    return undefined;
}

/** Reads `byte` at `at`, which is no quote. Where the list or the object ends there, past it. */
function atBracket(at: number, byte: number, reading: Reading): number | undefined {
    if (reading.within !== undefined) {
        return undefined;
    }
    if (opens(byte)) {
        reading.depth++;
    } else if (closes(byte)) {
        reading.depth--;
        if (reading.depth === 0) {
            return at + 1;
        }
    }
    return undefined;
}
