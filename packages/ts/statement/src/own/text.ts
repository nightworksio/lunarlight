// Turning the bytes of a file into text, and tidying what a bank pads. What counts as white space
// is what the Rust crate counts: Unicode's, which has U+0085 and not the byte order mark that
// JavaScript's `trim` takes off as well.

/** The white space of Unicode, as a class of a regular expression. */
const SPACE = String.raw`\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000`;
const ONE_SPACE = new RegExp(`[${SPACE}]`);
const LEADING = new RegExp(`^[${SPACE}]+`);
const RUNS = new RegExp(`[${SPACE}]+`);

/** The byte order mark some exports open with. It is not part of the first field. */
const BOM = '\ufeff';

/**
 * What the bytes `0x80` to `0x9F` are in Windows-1252, where Latin-1 has control characters. The
 * five that Windows-1252 leaves undefined keep the control character, as browsers read them.
 */
const WINDOWS_1252 = '€\u0081‚ƒ„…†‡ˆ‰Š‹Œ\u008dŽ\u008f' + '\u0090‘’“”•–—˜™š›œ\u009džŸ';

const utf8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

export const trimStart = (text: string): string => text.replace(LEADING, '');
export const trimEnd = (text: string): string => trimmedEnd(text, ONE_SPACE);
export const trim = (text: string): string => trimEnd(trimStart(text));

/**
 * `text` without the characters `one` matches at its end. `one` matches a single character, and is
 * neither global nor sticky. The end is read a character at a time, where a pattern anchored at
 * the end would be tried again from every character of a long run.
 */
export function trimmedEnd(text: string, one: RegExp): string {
    let end = text.length;
    while (one.test(text.charAt(end - 1))) {
        end -= 1;
    }
    return text.slice(0, end);
}

/** The words of `text`, between its runs of white space. */
export function words(text: string): string[] {
    return text.split(RUNS).filter((word) => word !== '');
}

/** `text` without the byte order mark it may open with. */
export function withoutBom(text: string): string {
    return text.startsWith(BOM) ? text.slice(1) : text;
}

/** `bytes` as UTF-8, or nothing where they are not. */
export function asUtf8(bytes: Uint8Array): string | undefined {
    try {
        return utf8.decode(bytes);
    } catch {
        return undefined;
    }
}

/**
 * The text of a line-based export. A file that is valid UTF-8 is UTF-8. One that is not was written
 * by a bank still on Windows-1252, and is read as that: every byte has a character there, so the
 * name of a counterparty stays a name, and every language decodes it to the same text.
 */
export function decode(bytes: Uint8Array): string {
    const text = asUtf8(bytes);
    if (text !== undefined) {
        return withoutBom(text);
    }
    let decoded = '';
    for (const byte of bytes) {
        decoded +=
            byte >= 0x80 && byte < 0xa0
                ? WINDOWS_1252.charAt(byte - 0x80)
                : String.fromCodePoint(byte);
    }
    return decoded;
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

/** How many bytes `text` is in UTF-8, which is what every ceiling counts. */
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
    const trimmed = trim(text);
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

/** `candidate` when it is a reference, and nothing when it is blank or a placeholder for none. */
export function reference(candidate: string | undefined): string | undefined {
    const given = candidate === undefined ? undefined : stated(candidate);
    return given === undefined || NO_REFERENCE.has(given.toUpperCase()) ? undefined : given;
}

/** Whether every character of `text` is an ASCII digit, which the empty text is. */
export function digits(text: string): boolean {
    return /^\d*$/.test(text);
}

/** `text` with its ASCII letters small, and every other character as it is. */
export function asciiLower(text: string): string {
    return text.replace(/[A-Z]/g, (letter) => letter.toLowerCase());
}
