// Turning the bytes of a file into text, and tidying what a bank pads. What counts as white space
// is what the Rust crate counts: Unicode's, which has U+0085 and not the byte order mark that
// JavaScript's `trim` takes off as well.

import { trimmedWhite, upper } from '@nightworksio/lunarlight-bytes';
import { CsvError, Limits, Reading } from '@nightworksio/lunarlight-csv';

import { notText } from './refused.ts';

/**
 * The runs of Unicode's white space, which part words. Unicode's `White_Space` property is the set
 * Rust's `char::is_whitespace` takes: JavaScript's `\s` but for the byte order mark, which Unicode
 * does not count, and with U+0085, which `\s` leaves out.
 */
const RUNS = /\p{White_Space}+/u;

/** The byte order mark some exports open with. It is not part of the first field. */
const BOM = '\ufeff';

// The white space at a text's edges is taken off by `bytes`, a character at a time.
export {
    trimmedWhite as trim,
    trimmedWhiteEnd as trimEnd,
    trimmedWhiteStart as trimStart,
} from '@nightworksio/lunarlight-bytes';

/** The words of `text`, between its runs of white space. */
export function words(text: string): string[] {
    return text.split(RUNS).filter((word) => word !== '');
}

/** `text` without the byte order mark it may open with. */
export function withoutBom(text: string): string {
    return text.startsWith(BOM) ? text.slice(1) : text;
}

/**
 * The text of a line-based export, as the csv package reads a file. A file that opens with a byte
 * order mark of UTF-16 is UTF-16, as a spreadsheet saves "Unicode text". One that is valid UTF-8 is
 * UTF-8, without its byte order mark. One that is neither was written by a bank still on
 * Windows-1252, and is read as that: every byte has a character there, so the name of a
 * counterparty stays a name, and every language decodes it to the same text. No bound is set here:
 * every reader admits its file to its limits first.
 *
 * @throws {StatementError} `not_text` for UTF-16 with half of a surrogate pair or of a code unit in
 *     it
 */
export function decode(bytes: Uint8Array): string {
    try {
        return new Reading(new Limits(Number.MAX_SAFE_INTEGER)).windows1252().decode(bytes);
    } catch (error) {
        throw error instanceof CsvError ? notText() : error;
    }
}

/**
 * The lines of `text` as Rust's `str::lines` gives them: each ends at `\n`, which a `\r` before it
 * ends with, and a last line that is empty is none.
 */
export function lines(text: string): string[] {
    const parts = text.split('\n');
    const ended = parts.length - 1;
    if (parts[ended] === '') {
        parts.pop();
    }
    return parts.map((line, at) => (at < ended && line.endsWith('\r') ? line.slice(0, -1) : line));
}

/**
 * `text` cut after its first `count` bytes of UTF-8, or nothing where it is shorter or a character
 * spans the cut, as Rust's `split_at_checked` cuts.
 */
export function splitAtBytes(text: string, count: number): [string, string] | undefined {
    let bytes = 0;
    let at = 0;
    while (bytes < count && at < text.length) {
        const glyph = String.fromCodePoint(Number(text.codePointAt(at)));
        bytes += bytesOf(glyph);
        at += glyph.length;
    }
    return bytes === count ? [text.slice(0, at), text.slice(at)] : undefined;
}

/** How many bytes `text` is in UTF-8, which is what every limit counts. */
export function bytesOf(text: string): number {
    let count = 0;
    for (let at = 0; at < text.length; at++) {
        count += unitBytes(text.charCodeAt(at));
    }
    return count;
}

/** How many bytes of UTF-8 the unit of UTF-16 `unit` stands for: a pair of surrogates is four, two for each half. */
function unitBytes(unit: number): number {
    if (unit < 0x80) {
        return 1;
    }
    return unit < 0x800 || (unit >= 0xd800 && unit < 0xe000) ? 2 : 3;
}

/**
 * `text` with every run of white space made one space, and none at either end. A narrative arrives
 * padded to a column width and broken over lines.
 */
export function collapse(text: string): string {
    return words(text).join(' ');
}

/**
 * `text` without the white space around it, or nothing when nothing is left. A field a bank left
 * blank states nothing, which is not the empty string.
 */
export function stated(text: string): string | undefined {
    const trimmed = trimmedWhite(text);
    return trimmed === '' ? undefined : trimmed;
}

/** The line `offset` units into `text` is on, counted from one: a line ends at `\n`. */
export function lineOf(text: string, offset: number): number {
    let line = 1;
    for (let at = text.indexOf('\n'); at !== -1 && at < offset; at = text.indexOf('\n', at + 1)) {
        line++;
    }
    return line;
}

/** What a bank writes in a reference field that carries no reference. */
const NO_REFERENCE: ReadonlySet<string> = new Set(['NOTPROVIDED', 'NONREF']);

/**
 * `candidate` when it is a reference, and nothing when it is blank or a placeholder for none, in
 * any case of ASCII: the placeholders are a format's words, and Unicode's capitals would make a
 * dotless `ı` an `I`.
 */
export function reference(candidate: string | undefined): string | undefined {
    const given = candidate === undefined ? undefined : stated(candidate);
    return given === undefined || NO_REFERENCE.has(upper(given)) ? undefined : given;
}

/** Whether every character of `text` is an ASCII digit, which the empty text is. */
export function digits(text: string): boolean {
    return /^\d*$/.test(text);
}
