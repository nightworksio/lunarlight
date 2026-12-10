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
        const ended = found > start && text[found - 1] === '\r';
        lines.push({ start, content: found < 0 ? text.length : ended ? found - 1 : found, end });
        start = end;
    }
    return lines;
}

/** The line end of the text's first line, `\r\n` or `\n`, or `\n` for a text of one line. */
export function lineEnd(text: string): string {
    const found = text.indexOf('\n');
    return found > 0 && text[found - 1] === '\r' ? '\r\n' : '\n';
}

/** Rust's white space, Unicode's, which `QChar::isSpace` takes too: each one code unit. */
const WHITE = /^[\t-\r \u0085\u00A0\u1680\u2000-\u200A\u2028\u2029\u202F\u205F\u3000]$/u;

/**
 * `text` with Unicode's white space at its edges taken off, as Rust's `trim` takes it, a character
 * at a time from each end.
 */
export function trimmed(text: string): string {
    let start = 0;
    let end = text.length;
    while (start < end && WHITE.test(text.charAt(start))) {
        start++;
    }
    while (end > start && WHITE.test(text.charAt(end - 1))) {
        end--;
    }
    return text.slice(start, end);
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

/**
 * Where a line that is taken out starts: where it starts, or, for a last line with no line end,
 * where the line end before it starts.
 */
export function removedFrom(text: string, start: number, end: number): number {
    if (end < text.length || text.endsWith('\n')) {
        return start;
    }
    const before = text.slice(0, start);
    if (before.endsWith('\r\n')) {
        return start - 2;
    }
    return before.endsWith('\n') ? start - 1 : start;
}
