// Where a text's lines are, one after another, without an index.

import {
    counted,
    firstLineEnd,
    joined,
    lineAt,
    lossy,
    utf8,
} from '@nightworksio/lunarlight-shared';

import { LinesError } from './error.ts';
import { continues } from './position.ts';

/**
 * Which line ends a text's lines end at.
 *
 * `\n` and `\r\n` end a line under both, so a text written on Windows has the lines the same text
 * has anywhere else, and `\r\n` is one line end, never two. What they differ on is a lone `\r`, the
 * line end of classic Mac OS, which some tools count and others read as a character of the line. A
 * position agrees with the tool it is shown beside only when both count the same ends, so the
 * caller says which.
 *
 * - `all`: `\n`, `\r\n` and a lone `\r`, the ends the Language Server Protocol and CommonMark
 *   count, so a line is the one an editor shows and a Markdown parser reads.
 * - `newline`: `\n`, and `\r\n` as one; a lone `\r` is a character of its line. These are the ends
 *   compilers, tree-sitter, `git` and `wc -l` count.
 *
 * No other character ends a line, U+2028, U+2029 and U+0085 included: the Language Server Protocol
 * counts none of them, so an editor's line numbers do not either.
 */
export type Ends = 'all' | 'newline';

/**
 * The line end a line ends in, by its name: `lf` for `\n`, `crlf` for `\r\n`, and `cr` for a lone
 * `\r`, which only the ends `all` read as a line end.
 */
export type LineEnd = 'lf' | 'crlf' | 'cr';

/** Each line end itself, by its name. */
export const LINE_ENDS: Readonly<Record<LineEnd, string>> = { lf: '\n', crlf: '\r\n', cr: '\r' };

/**
 * The line end the first line of `text` ends in, as `ends` ends it, or nothing for a text of one
 * line.
 *
 * This is the one answer to which line end a text is written with, for every editor that adds a
 * line to one. A text whose lines end in more than one way is written with its first, which a
 * reader sees without reading the rest and which stays the answer however much is added below it.
 * A text of one line shows none, and the caller says what it is given. Under `newline` a lone `\r`
 * is a character of its line, so the answer is never `cr`, and a `\r` just before the first `\n`
 * is that line end's own.
 */
export function firstEnd(text: string, ends: Ends = 'all'): LineEnd | undefined {
    switch (firstLineEnd(text, ends === 'all')) {
        case '\n':
            return 'lf';
        case '\r\n':
            return 'crlf';
        case '\r':
            return 'cr';
        default:
            return undefined;
    }
}

/** A part of a text, its bytes of UTF-8 from `start` up to `end`, as `[start, end]`. */
export type Range = readonly [start: number, end: number];

/** One line of a text: its number, and its bytes with and without the line end. */
export interface Line {
    /** Its number, from 1. */
    readonly number: number;
    /** Its bytes without its line end: what an editor shows as the line. */
    readonly content: Range;
    /**
     * Its bytes with its line end. The next line starts where this ends. The last line has no line
     * end, so for it the two are the same.
     */
    readonly whole: Range;
}

const NEWLINE = 0x0a;
const RETURN = 0x0d;

/** Whether `byte` ends a line under `ends`, or begins the `\r\n` that does. */
function endsAt(ends: Ends, byte: number | undefined): boolean {
    return byte === NEWLINE || (ends === 'all' && byte === RETURN);
}

/**
 * Where the content of the line `start` to `end` of `bytes` ends: before the line end it ends in,
 * if it ends in one.
 */
export function contentEnd(ends: Ends, bytes: Uint8Array, start: number, end: number): number {
    const last = end > start ? bytes[end - 1] : undefined;
    if (last === NEWLINE) {
        // A `\r` just before a line's `\n` is in the line: had it ended the line before, the two
        // would have been one line end, `\r\n`.
        return bytes[end - 2] === RETURN ? end - 2 : end - 1;
    }
    return ends === 'all' && last === RETURN ? end - 1 : end;
}

/**
 * Where the line whose content runs to `at` of `bytes` ends: past its line end, which is two bytes
 * for `\r\n` and one for any other, or at the end of a text whose last line has none.
 */
function endPast(bytes: Uint8Array, at: number): number {
    if (at === bytes.length) {
        return at;
    }
    return bytes[at] === RETURN && bytes[at + 1] === NEWLINE ? at + 2 : at + 1;
}

/** The lines of `bytes`, first to last, as `ends` ends them. */
export function* linesIn(bytes: Uint8Array, ends: Ends): Generator<Line, void, undefined> {
    let start = 0;
    for (let number = 1; ; number++) {
        let at = start;
        while (at < bytes.length && !endsAt(ends, bytes[at])) {
            at++;
        }
        const last = at === bytes.length;
        const end = endPast(bytes, at);
        yield {
            number,
            content: [start, contentEnd(ends, bytes, start, end)],
            whole: [start, end],
        };
        if (last) {
            return;
        }
        start = end;
    }
}

/**
 * The lines of `text`, first to last, as `ends` ends them, every line end where left out, each in
 * bytes of its UTF-8.
 *
 * A text has one line more than it has line ends: an empty text is one empty line, and a text that
 * ends in a line end has an empty last line after it, where an editor puts the cursor at its end.
 * For a text asked about more than once, `Lines` finds a line without walking the ones before it.
 */
export function split(text: string, ends: Ends = 'all'): Generator<Line, void, undefined> {
    return linesIn(utf8(text), ends);
}

/**
 * The line of `bytes`, which need not all be UTF-8, that the byte `offset` is on, from 1, as `ends`
 * ends them: counted by `shared`' `lineAt`, the count a refusal's line is, so that a file has one
 * count of its lines.
 */
export function lineIn(bytes: Uint8Array, ends: Ends, offset: number): number {
    return lineAt(bytes, offset, ends === 'all');
}

/**
 * The line the byte `offset` of `text`'s UTF-8 is on, from 1, as `ends` ends them, without building
 * an index.
 *
 * A line end is on the line it ends. A byte inside a character is on the character's line. An
 * offset past the end of the text is on the last line, where the text ends: an error found where a
 * text stops short is shown there. It reads the text up to the offset, so it is for one question
 * about a text; `Lines.lineOf` answers many.
 *
 * @throws {RangeError} where `offset` is no offset: not a whole number, or below 0
 */
export function lineOf(text: string, ends: Ends, offset: number): number {
    return lineIn(utf8(text), ends, counted(offset, 'an offset'));
}

/**
 * `text` without the bytes of each of `ranges` of its UTF-8, which name whole characters of it,
 * each range starting at or after the one before it; ranges that overlap are taken out as the one
 * they make.
 *
 * An editor that takes lines out of a file names each with its line end, and the last line of a
 * file may have none. So where what is taken reaches the end of a text whose last line has no line
 * end, the line end before it goes too, and no empty line is left at the end: that line end is the
 * one what is left ends in, as `ends` ends lines, however many lines taken out come after it. A
 * text that ends in a line end keeps the one before what is taken, which is its own from then on.
 *
 * @throws {LinesError} where a range names no part of the text, and nothing is taken out:
 *     `out_of_order` where it ends before it starts or starts before the one before it, `past_end`
 *     where it ends past the end of the text, and `inside_character` where it starts or ends inside
 *     a character, which would leave a part of it
 */
export function without(text: string, ranges: readonly Range[], ends: Ends = 'all'): string {
    const bytes = utf8(text);
    const kept: Uint8Array[] = [];
    let at = 0;
    let after = 0;
    for (const [start, end] of ranges) {
        named(bytes, start, end, after);
        after = start;
        kept.push(bytes.subarray(at, start));
        at = Math.max(at, end);
    }
    const left = joined(kept);
    const rest = bytes.subarray(at);
    // Only a text whose last line has no line end loses the one before what is taken from its end.
    const bare = rest.length === 0 && contentEnd(ends, bytes, 0, bytes.length) === bytes.length;
    const cut = bare ? contentEnd(ends, left, 0, left.length) : left.length;
    return lossy(joined([left.subarray(0, cut), rest]));
}

/**
 * Throws where `start` to `end` names no part of `bytes` of whole characters starting at or after
 * `after`, where the range before it starts.
 */
function named(bytes: Uint8Array, start: number, end: number, after: number): void {
    if (end < start) {
        throw LinesError.outOfOrder(end, start);
    }
    if (start < after) {
        throw LinesError.outOfOrder(start, after);
    }
    if (end > bytes.length) {
        throw LinesError.pastEnd(end, bytes.length);
    }
    for (const at of [start, end]) {
        if (continues(bytes[at])) {
            let character = at;
            while (continues(bytes[character])) {
                character--;
            }
            throw LinesError.insideCharacter(character);
        }
    }
}
