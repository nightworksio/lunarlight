// The lines of a file, as the Rust crate reads them: a line ends at `\n`, a `\r` before which is
// part of its end, and a lone `\r` is a character of its line, but in the formats whose readers
// count one, YAML and JSON, which are held to their bounds on those lines.

import {
    columnOf,
    first,
    lineAt,
    longerThan,
    type Placed,
    placed,
    utf8,
} from '@nightworksio/lunarlight-shared';
import { type Ends, linesIn } from '@nightworksio/lunarlight-lines';

import { ConfigError } from './error.ts';
import type { Limits } from './limits.ts';

/** One line: where it starts, where its text ends before its line end, and where the next starts. */
export interface Line {
    readonly start: number;
    readonly content: number;
    readonly end: number;
}

/**
 * Every line of `text` that holds a character, its line end among them.
 *
 * @throws {ConfigError} as `within` throws for these line ends
 */
export function linesOf(text: string, limits: Limits): Line[] {
    within(text, limits, 'newline');
    const lines: Line[] = [];
    for (let start = 0; start < text.length;) {
        const found = text.indexOf('\n', start);
        const feed = found < 0 ? text.length : found;
        const end = Math.min(feed + 1, text.length);
        // A line's content ends before its `\r\n`, or at its `\n`, or with the text. What is before a
        // `\n` that starts a line is the last one's end, and before no `\n` is nothing.
        const content = text[found - 1] === '\r' ? found - 1 : feed;
        lines.push({ start, content, end });
        start = end;
    }
    return lines;
}

/**
 * Holds `text` to `limits`, its lines counted as its format's `ends` end them, the ends its errors
 * are placed on too: so a file's lines are one count to the bound and to every error about it.
 *
 * @throws {ConfigError} `too_large` for a text past the limits, `too_many_lines` at the first line
 * past them
 */
export function within(text: string, limits: Limits, ends: Ends): void {
    const bytes = limits.mostBytes();
    const most = limits.mostLines();
    // A text past the bound is not encoded whole: each character is at least one byte, so the byte
    // at the bound is within one character more than the bound counts bytes.
    if (longerThan(text, bytes)) {
        throw new ConfigError(
            'too_large',
            placedOn(utf8(first(text, bytes + 1)), bytes, bytes, ends),
        );
    }
    const encoded = utf8(text);
    let count = 0;
    for (const line of linesIn(encoded, ends)) {
        const [start, end] = line.whole;
        // The empty line after a last line end holds nothing to count.
        if (start === end) {
            continue;
        }
        if (count === most) {
            throw new ConfigError('too_many_lines', placedOn(encoded, start, most, ends));
        }
        count++;
    }
}

/** The place of byte `at` of `bytes`, on the lines `ends` ends, with the bound passed. */
function placedOn(bytes: Uint8Array, at: number, limit: number, ends: Ends): Placed {
    if (ends === 'newline') {
        return placed(bytes, at, limit);
    }
    return { at, line: lineAt(bytes, at), column: columnOf(bytes, at, true), most: limit };
}

/** Where the line that `at` is on starts: past the last `\n` or `\r` before it. */
export function lineStart(text: string, at: number): number {
    let start = at;
    while (start > 0 && text[start - 1] !== '\n' && text[start - 1] !== '\r') {
        start--;
    }
    return start;
}

/** Whether `text` holds a line end of any kind, which what is written into one line cannot. */
export function breaks(text: string): boolean {
    return /[\n\r]/u.test(text);
}
