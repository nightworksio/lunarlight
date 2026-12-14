// The lines of a file, as the Rust crate reads them: a line ends at `\n`, a `\r` before which is
// part of its end, and a lone `\r` is a character of its line.

import { utf8 } from '@nightworksio/lunarlight-bytes';

import { ConfigError, placed } from './error.ts';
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
    // Each UTF-16 code unit is at least one byte, so a text of more units than the bound is refused
    // before it is encoded; only what reaches the bound is, for the line the error names.
    if (text.length > bytes) {
        throw new ConfigError('too_large', placed(utf8(text.slice(0, bytes)), bytes, bytes));
    }
    const encoded = utf8(text);
    if (encoded.length > bytes) {
        throw new ConfigError('too_large', placed(encoded, bytes, bytes));
    }
    const lines: Line[] = [];
    for (let start = 0; start < text.length;) {
        if (lines.length === most) {
            const at = utf8(text.slice(0, start)).length;
            throw new ConfigError('too_many_lines', placed(encoded, at, most));
        }
        const found = text.indexOf('\n', start);
        const end = found < 0 ? text.length : found + 1;
        // A line's content ends before its `\r\n`, or at its `\n`, or with the text.
        let content = found < 0 ? text.length : found;
        if (found > start && text[found - 1] === '\r') {
            content -= 1;
        }
        lines.push({ start, content, end });
        start = end;
    }
    return lines;
}

/** The line end of the text's first line, `\r\n` or `\n`, or `\n` for a text of one line. */
export function lineEnd(text: string): string {
    const found = text.indexOf('\n');
    return found > 0 && text[found - 1] === '\r' ? '\r\n' : '\n';
}

/** Where the line that `at` is on starts: past the last `\n` or `\r` before it. */
export function lineStart(text: string, at: number): number {
    let start = at;
    while (start > 0 && text[start - 1] !== '\n' && text[start - 1] !== '\r') {
        start--;
    }
    return start;
}

/** The indentation of the line of `text` that starts at `start`: the spaces and tabs it starts with. */
export function indentAt(text: string, start: number): string {
    let end = start;
    while (text[end] === ' ' || text[end] === '\t') {
        end += 1;
    }
    return text.slice(start, end);
}

/** Whether `text` holds a line end of any kind, which what is written into one line cannot. */
export function breaks(text: string): boolean {
    return /[\n\r]/u.test(text);
}

/**
 * `text` with the characters of each of `ranges`, in order and apart from one another, taken out.
 * Where the last ends a text with no line end after its last line, the line end before it goes too,
 * so that no empty line is left at the end; that line end is the one before what is left of the
 * text, however many lines taken out come between.
 */
export function taken(text: string, ranges: readonly (readonly [number, number])[]): string {
    let left = '';
    let kept = 0;
    for (const [start, end] of ranges) {
        left += text.slice(kept, start);
        kept = end;
    }
    if (kept === text.length && !text.endsWith('\n')) {
        left = left.replace(/\r?\n$/u, '');
    }
    return left + text.slice(kept);
}
