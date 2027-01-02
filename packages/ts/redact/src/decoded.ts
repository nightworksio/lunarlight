// A known value as a text writes it escaped: in a URL, in a form and in a JSON string.
//
// Each encoder chooses what it escapes, and in which case it writes the digits, so a value spelled
// as one encoder writes it is missed where another wrote it. So each line is also read decoded,
// once for each of these escapes, and a value found in a reading is taken out of the bytes it was
// read from. One reading answers for every encoder of its kind.

import { append, same, utf8 } from '@nightworksio/lunarlight-shared';
import { hexDigit } from '@nightworksio/lunarlight-encoding';

import { type Like, noneOf } from './bytes.ts';
import { type Range, run } from './scan.ts';

/** The most bytes one escape is written in: a character past U+FFFF as JSON writes it, a pair. */
export const MOST_ESCAPE_BYTES = 12;

/** The most bytes a reading takes for one byte of a value: `\u00XX`. */
export const MOST_PER_BYTE = 6;

/**
 * The escapes a line is read as.
 *
 * - `percent`: `%` and two hexadecimal digits in either case, as a URL writes a byte.
 * - `form`: the same, and `+` as a space, as a form writes one.
 * - `json`: `\"`, `\\`, `\/`, `\b`, `\f`, `\n`, `\r`, `\t`, and `\u` and four hexadecimal digits in
 *   either case, a pair of them for a character past U+FFFF, as a JSON string writes them. A `\u`
 *   of half a pair alone says no character, and is read as it is.
 */
type Escapes = 'percent' | 'form' | 'json';

/** Every reading, in the order a line is read in. */
const ESCAPES: readonly Escapes[] = ['percent', 'form', 'json'];

const PERCENT = 0x25;
const PLUS = 0x2b;
const BACKSLASH = 0x5c;

/** What a JSON string's escape of one sign says, by the sign after the backslash. */
const SIGNS: ReadonlyMap<number, number> = new Map([
    [0x22, 0x22],
    [BACKSLASH, BACKSLASH],
    [0x2f, 0x2f],
    [0x62, 0x08],
    [0x66, 0x0c],
    [0x6e, 0x0a],
    [0x72, 0x0d],
    [0x74, 0x09],
]);

const U = 0x75;

/** A line as it reads decoded: its bytes, and for each the bytes of the line it was read from. */
export interface Reading {
    readonly bytes: Uint8Array;
    readonly from: readonly Range[];
}

/** What begins no escape of each kind. */
const PLAIN: Readonly<Record<Escapes, Like>> = {
    percent: noneOf('%'),
    form: noneOf('%+'),
    json: noneOf('\\'),
};

/**
 * How many bytes the escape of `escapes` at `at` in `text` is written in, with what it says added
 * to `out`; nothing where none starts there.
 */
function read(escapes: Escapes, text: Uint8Array, at: number, out: number[]): number | undefined {
    const first = text[at];
    if (escapes === 'form' && first === PLUS) {
        out.push(0x20);
        return 1;
    }
    if (escapes !== 'json' && first === PERCENT) {
        const high = hexDigit(text[at + 1]);
        const low = hexDigit(text[at + 2]);
        if (high === undefined || low === undefined) {
            return undefined;
        }
        out.push((high << 4) | low);
        return 3;
    }
    if (escapes === 'json' && first === BACKSLASH) {
        const sign = text[at + 1];
        if (sign === U) {
            return unicode(text, at, out);
        }
        const said = sign === undefined ? undefined : SIGNS.get(sign);
        if (said === undefined) {
            return undefined;
        }
        out.push(said);
        return 2;
    }
    return undefined;
}

/**
 * The character the `\u` escape at `at` in `text` says, or the pair of them, added to `out` as
 * UTF-8, and how many bytes it is written in.
 */
function unicode(text: Uint8Array, at: number, out: number[]): number | undefined {
    const first = code(text, at);
    if (first === undefined) {
        return undefined;
    }
    let character = first;
    let length = 6;
    if (first >= 0xd800 && first < 0xdc00) {
        const second = code(text, at + 6);
        if (second === undefined || second < 0xdc00 || second >= 0xe000) {
            return undefined;
        }
        character = 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00);
        length = 12;
    } else if (first >= 0xdc00 && first < 0xe000) {
        // Half a pair alone is no character.
        return undefined;
    }
    append(out, utf8(String.fromCodePoint(character)));
    return length;
}

/** The number the `\u` escape at `at` in `text` writes. */
function code(text: Uint8Array, at: number): number | undefined {
    if (text[at] !== BACKSLASH || text[at + 1] !== U) {
        return undefined;
    }
    let number = 0;
    for (let digit = at + 2; digit < at + 6; digit++) {
        const value = hexDigit(text[digit]);
        if (value === undefined) {
            return undefined;
        }
        number = (number << 4) | value;
    }
    return number;
}

/** `line` read with `escapes`, or nothing where it holds none: that reading is the line. */
function reading(escapes: Escapes, line: Uint8Array): Reading | undefined {
    const plain = PLAIN[escapes];
    if (run(line, plain, 0) === line.length) {
        return undefined;
    }
    const bytes: number[] = [];
    const from: Range[] = [];
    let isEscaped = false;
    let at = 0;
    while (at !== line.length) {
        const length = read(escapes, line, at, bytes);
        if (length === undefined) {
            // It is read as it is, and so is what is between it and the next sign of an escape.
            const end = run(line, plain, at + 1);
            append(bytes, line.subarray(at, end));
            for (; at !== end; at++) {
                from.push([at, at + 1]);
            }
            continue;
        }
        isEscaped = true;
        const end = at + length;
        while (from.length < bytes.length) {
            from.push([at, end]);
        }
        at = end;
    }
    return isEscaped ? { bytes: Uint8Array.from(bytes), from } : undefined;
}

/** The readings of `line` that are not the line, each once. */
export function readings(line: Uint8Array): Reading[] {
    const found: Reading[] = [];
    for (const escapes of ESCAPES) {
        const read = reading(escapes, line);
        if (read !== undefined && found.every(({ bytes }) => !same(bytes, read.bytes))) {
            found.push(read);
        }
    }
    return found;
}

/**
 * The last place at or before `at` where `text`, read from its start, is between two escapes in
 * every reading: where it may be cut, and what follows read alone reads as it does in the whole.
 *
 * Where it is cut matters: the `n` after `\\` is a letter, and after a lone `\` it is a line's end.
 */
export function quiet(text: Uint8Array, at: number): number {
    const until = Math.min(at, text.length);
    const out: number[] = [];
    const next = (escapes: Escapes, from: number): number => {
        out.length = 0;
        return from + (read(escapes, text, from, out) ?? 1);
    };
    let percent = 0;
    let json = 0;
    let found = 0;
    while (json <= until) {
        if (percent < json) {
            percent = next('percent', percent);
            continue;
        }
        if (percent === json) {
            found = json;
        }
        json = next('json', json);
    }
    return found;
}
