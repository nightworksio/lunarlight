// What an editor of a file of lines asks of its text: the place of a byte as an editor counts it,
// the line end a line added to it takes, a line's indentation, and the text with some of it taken
// out.

import { firstLineEnd } from './refused.ts';
import { byteLength, utf8 } from './text.ts';

/** Where in a file a fault is: its byte of UTF-8, its line and its column, and the bound passed. */
export interface Placed {
    readonly at: number;
    readonly line: number;
    readonly column: number;
    readonly limit?: number;
}

/**
 * The place of byte `at` of `text`'s UTF-8: its line is one more than the `\n`s before it, and its
 * column one more than the characters between the last of them and it.
 */
export function placed(text: Uint8Array, at: number, limit?: number): Placed {
    let line = 1;
    for (const byte of text.subarray(0, at)) {
        line += byte === 0x0a ? 1 : 0;
    }
    const column = columnOf(text, at, false);
    return limit === undefined ? { at, line, column } : { at, line, column, limit };
}

/**
 * The column of byte `at` of `text`, from 1, in characters on its line: lines end at `\n`, and,
 * where `everyCr`, at a lone `\r` too. A byte inside a character is that character's, and one past
 * the end is where the text ends.
 */
export function columnOf(text: Uint8Array, at: number, everyCr: boolean): number {
    // `text` is UTF-8, whose first byte starts a character, and past its end is no byte.
    let end = Math.min(at, text.length);
    while (((text[end] ?? 0) & 0xc0) === 0x80) {
        end -= 1;
    }
    let start = end;
    for (; start > 0; start -= 1) {
        const before = text[start - 1];
        if (before === 0x0a || (everyCr && before === 0x0d && text[start] !== 0x0a)) {
            break;
        }
    }
    let column = 1;
    for (const byte of text.subarray(start, end)) {
        column += (byte & 0xc0) === 0x80 ? 0 : 1;
    }
    return column;
}

/** How many bytes of UTF-8 the first `at` UTF-16 units of `text` are. */
export function bytesBefore(text: string, at: number): number {
    return utf8(text.slice(0, at)).length;
}

/**
 * Where `ranges` of `text`'s UTF-16 units, in the order they start, are in its UTF-8: what an editor
 * that finds its places in a string hands to one that takes bytes. One range may overlap another.
 * What is before a range is counted on from the start of the one before it, so many ranges cost no
 * more than a pass or two over the text.
 */
export function byteRanges(
    text: string,
    ranges: readonly (readonly [number, number])[],
): [number, number][] {
    const found: [number, number][] = [];
    let from = 0;
    let before = 0;
    for (const [start, end] of ranges) {
        before += byteLength(text.slice(from, start));
        found.push([before, before + byteLength(text.slice(start, end))]);
        from = start;
    }
    return found;
}

/** The line end of the text's first line, `\r\n` or `\n`, or `\n` for a text of one line. */
export function lineEnd(text: string): string {
    // A lone `\r` is a character of its line, in every format here.
    return firstLineEnd(text, false) ?? '\n';
}

/** The indentation of the line of `text` that starts at `start`: the spaces and tabs it starts with. */
export function indentAt(text: string, start: number): string {
    let end = start;
    while (text[end] === ' ' || text[end] === '\t') {
        end += 1;
    }
    return text.slice(start, end);
}

/**
 * `text` with the characters of each of `ranges`, in the order they start, taken out, where one may
 * overlap another.
 * Where the last ends a text with no line end after its last line, the line end before it goes too,
 * so that no empty line is left at the end; that line end is the one before what is left of the
 * text, however many lines taken out come between.
 */
export function taken(text: string, ranges: readonly (readonly [number, number])[]): string {
    let left = '';
    let kept = 0;
    for (const [start, end] of ranges) {
        left += text.slice(kept, start);
        kept = Math.max(kept, end);
    }
    if (kept === text.length && !text.endsWith('\n')) {
        left = left.replace(/\r?\n$/u, '');
    }
    return left + text.slice(kept);
}

/**
 * What a refusal of a file says of itself: its message, the line it is at where a place in the
 * file is the reason, and the key path of the setting it is about where it is about one.
 */
export interface Worded {
    readonly message: string;
    readonly line: number | undefined;
    readonly path: readonly string[] | undefined;
}

/**
 * The message of `refusal` with the key path of the setting it is about, for a caller that shows
 * it to the file's author: `line 3, column 5, setting server.port: …` for a refusal at a line,
 * whose message starts with its place as `placed` says it, and `setting server.port: …` for one
 * at none. The path is written as a dotted path is read back, a `.` or a `\` within a step behind
 * a `\`. A message about no one setting is said as it is.
 */
export function withSetting(refusal: Worded): string {
    const { message, path } = refusal;
    if (path === undefined) {
        return message;
    }
    const dotted = path.map((step) => step.replace(/[.\\]/gu, String.raw`\$&`)).join('.');
    const setting = `setting ${dotted}`;
    if (refusal.line === undefined) {
        return `${setting}: ${message}`;
    }
    // A placed message is its place, then `: ` and what is wrong.
    const cut = message.indexOf(': ');
    return `${message.slice(0, cut)}, ${setting}${message.slice(cut)}`;
}
