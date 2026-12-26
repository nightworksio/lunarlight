// The lines of a file, as the Rust crate reads them: a line ends at `\n`, a `\r` before which is
// part of its end, and a lone `\r` is a character of its line.

import { first, longerThan, placed, utf8 } from '@nightworksio/lunarlight-bytes';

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
 * @throws {ConfigError} `too_large` for a text past the limits, `too_many_lines` at the first line
 * past them
 */
export function linesOf(text: string, limits: Limits): Line[] {
    const bytes = limits.mostBytes();
    const most = limits.mostLines();
    // A text past the bound is not encoded whole: each character is at least one byte, so the byte
    // at the bound is within one character more than the bound counts bytes.
    if (longerThan(text, bytes)) {
        throw new ConfigError('too_large', placed(utf8(first(text, bytes + 1)), bytes, bytes));
    }
    const encoded = utf8(text);
    const lines: Line[] = [];
    for (let start = 0; start < text.length;) {
        if (lines.length === most) {
            const at = utf8(text.slice(0, start)).length;
            throw new ConfigError('too_many_lines', placed(encoded, at, most));
        }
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
