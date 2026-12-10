// Cutting a file into rows of cells.

import { textOf, validUpTo } from '@nightworksio/lunarlight-bytes';

import { CsvError } from './error.ts';
import { Limits } from './limits.ts';

/**
 * The delimiters a reading finds, in the order it prefers them: the comma of RFC 4180, the
 * semicolon of a spreadsheet whose decimal sign is the comma, the tab of "Unicode text", and the
 * pipe some exports use.
 */
export const DELIMITERS: readonly string[] = [',', ';', '\t', '|'];

/** The encoding a file was read in, by the name WHATWG's encoding standard gives it. */
export type Encoding = 'utf-8' | 'utf-16le' | 'utf-16be' | 'windows-1252';

/** The byte order mark, as text. */
const MARK = '\ufeff';

/**
 * What the bytes `0x80` to `0x9F` are in Windows-1252, where Latin-1 has control characters.
 * WHATWG's encoding standard leaves no byte undefined: the five Microsoft's table leaves out keep
 * the control character of their number, as every browser reads them.
 */
const WINDOWS_1252 = '€\u0081‚ƒ„…†‡ˆ‰Š‹Œ\u008dŽ\u008f\u0090‘’“”•–—˜™š›œ\u009džŸ';

/** The bytes of UTF-8 of the character whose code point is `point`. */
function widthOf(point: number): number {
    if (point < 0x80) {
        return 1;
    }
    if (point < 0x800) {
        return 2;
    }
    return point < 0x10000 ? 3 : 4;
}

/** One row of a file: the line it starts on, and its cells. Inspected, it shows neither. */
export class Row {
    readonly #line: number;
    readonly #cells: string[];

    /** @internal */
    constructor(line: number, cells: string[] = []) {
        this.#line = line;
        this.#cells = cells;
    }

    /** The line it starts on, counted from one at `\n`. */
    line(): number {
        return this.#line;
    }

    /** Its cells, without their quotes. */
    cells(): readonly string[] {
        return this.#cells;
    }

    /** The cell at `index`, from 0, or the empty text where the row is shorter. */
    cell(index: number): string {
        return this.#cells[index] ?? '';
    }

    /** Whether no cell holds anything but white space, as the empty line at the end of an export does not. */
    isBlank(): boolean {
        return this.#cells.every((cell) => BLANK.test(cell));
    }
}

/** A cell of nothing but the white space of Unicode, as Rust's `trim` takes it off. */
const BLANK = /^[\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]*$/;

/** The rows of a file, with the delimiter they were cut at and the encoding they were read in. */
export class Table {
    readonly #rows: readonly Row[];
    readonly #delimiter: string;
    readonly #encoding: Encoding;
    readonly #marked: boolean;

    /** @internal */
    constructor(rows: readonly Row[], delimiter: string, encoding: Encoding, marked: boolean) {
        this.#rows = rows;
        this.#delimiter = delimiter;
        this.#encoding = encoding;
        this.#marked = marked;
    }

    /** Its rows, in the order of the file. */
    rows(): readonly Row[] {
        return this.#rows;
    }

    /** The delimiter its rows were cut at: the one named, or the one found. */
    delimiter(): string {
        return this.#delimiter;
    }

    /** The encoding the file was read in. */
    encoding(): Encoding {
        return this.#encoding;
    }

    /** Whether the file opened with a byte order mark, which no cell holds. */
    marked(): boolean {
        return this.#marked;
    }
}

/**
 * How a file is read: its limits, its delimiter, and whether bytes that are not UTF-8 are read as
 * Windows-1252.
 *
 * The bytes are read as UTF-8, their byte order mark left out, or as UTF-16 in the byte order its
 * mark says, as Excel saves "Unicode text". The delimiter, unless the caller names one, is the one
 * of `,`, `;`, tab and `|` under which the first row has the most cells, cut as every row is; of
 * two with as many, the first in that order, and `,` where none cuts the first row at all.
 */
export class Reading {
    readonly #limits: Limits;
    readonly #delimiter: string | undefined;
    readonly #windows1252: boolean;

    /** @throws {RangeError} where `delimiter` is not one character */
    constructor(limits: Limits = new Limits(), delimiter?: string, windows1252 = false) {
        if (
            delimiter !== undefined &&
            String.fromCodePoint(delimiter.codePointAt(0) ?? 0) !== delimiter
        ) {
            throw new RangeError('a delimiter is one character');
        }
        this.#limits = limits;
        this.#delimiter = delimiter;
        this.#windows1252 = windows1252;
    }

    /** The same reading, within `limits`. */
    limits(limits: Limits): Reading {
        return new Reading(limits, this.#delimiter, this.#windows1252);
    }

    /**
     * The same reading, cutting every row at `delimiter` rather than at the one found.
     *
     * @throws {RangeError} where it is not one character
     */
    delimiter(delimiter: string): Reading {
        return new Reading(this.#limits, delimiter, this.#windows1252);
    }

    /** The same reading, with bytes that are not UTF-8 read as Windows-1252. */
    windows1252(): Reading {
        return new Reading(this.#limits, this.#delimiter, true);
    }

    /**
     * The rows of the file `bytes` hold.
     *
     * @throws {CsvError} for more bytes than are read, bytes that are not text, and what
     *     {@link Reading.text} refuses
     */
    read(bytes: Uint8Array): Table {
        const [text, encoding, marked] = decoded(
            bytes,
            this.#limits.mostBytes(),
            this.#windows1252,
        );
        const [rows, delimiter] = this.#cut(text);
        return new Table(rows, delimiter, encoding, marked);
    }

    /**
     * The text the file `bytes` hold is read as, before it is cut into rows, its byte order mark
     * left out: for a reader that looks at the text itself, as one that tells a file's format by
     * how it starts.
     *
     * @throws {CsvError} for more bytes than are read, or bytes that are not text
     */
    decode(bytes: Uint8Array): string {
        return decoded(bytes, this.#limits.mostBytes(), this.#windows1252)[0];
    }

    /**
     * The rows of `text`, read already, its byte order mark left out.
     *
     * @throws {CsvError} for a text of more bytes of UTF-8 than are read or that holds half of a
     *     surrogate pair, a quoted cell that never closes, and each other limit the text passes
     */
    text(text: string): Table {
        let [bytes, line] = [0, 1];
        for (let at = 0; at < text.length;) {
            const point = text.codePointAt(at) ?? 0;
            if (point >= 0xd800 && point < 0xe000) {
                throw new CsvError('not_text', { line, at: bytes });
            }
            line += point === 0x0a ? 1 : 0;
            bytes += widthOf(point);
            at += point > 0xffff ? 2 : 1;
        }
        const most = this.#limits.mostBytes();
        if (bytes > most) {
            throw new CsvError('too_large', { most });
        }
        const marked = text.startsWith(MARK);
        const [rows, delimiter] = this.#cut(marked ? text.slice(1) : text);
        return new Table(rows, delimiter, 'utf-8', marked);
    }

    /** The rows of `text`, and the delimiter they were cut at. */
    #cut(text: string): [Row[], string] {
        const delimiter = this.#delimiter ?? this.#found(text);
        return [cut(text, delimiter, this.#limits, false), delimiter];
    }

    /**
     * The delimiter under which the first row of `text` has the most cells. The first row is cut as
     * every row is, within the limit of a row and no other, and a first row that is refused under a
     * delimiter is no row under it.
     */
    #found(text: string): string {
        const all = Number.MAX_SAFE_INTEGER;
        const first = new Limits(all, all, this.#limits.mostRowBytes(), all);
        let [best, most] = [',', 1];
        for (const delimiter of DELIMITERS) {
            let count = 0;
            try {
                count = cut(text, delimiter, first, true)[0]?.cells().length ?? 0;
            } catch {
                // The first row is refused under this delimiter, so it is no row under it: the
                // cutter throws nothing but a refusal.
            }
            if (count > most) {
                [best, most] = [delimiter, count];
            }
        }
        return best;
    }
}

/**
 * The text of `bytes`, the encoding it was read in, and whether a byte order mark was left out:
 * UTF-16 in the byte order its mark says, UTF-8 without its mark, and where `windows1252` says so,
 * bytes that are not UTF-8 as Windows-1252. Nothing is replaced.
 */
function decoded(
    bytes: Uint8Array,
    most: number,
    windows1252: boolean,
): [string, Encoding, boolean] {
    if (bytes.length > most) {
        throw new CsvError('too_large', { most });
    }
    if (bytes[0] === 0xff && bytes[1] === 0xfe) {
        return [utf16(bytes, true), 'utf-16le', true];
    }
    if (bytes[0] === 0xfe && bytes[1] === 0xff) {
        return [utf16(bytes, false), 'utf-16be', true];
    }
    const mark = bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf ? 3 : 0;
    const body = bytes.subarray(mark);
    const text = textOf(body);
    if (text !== undefined) {
        return [text, 'utf-8', mark > 0];
    }
    if (windows1252) {
        return [Array.from(bytes, oldCharacter).join(''), 'windows-1252', false];
    }
    const read = validUpTo(body);
    throw notText(textOf(body.subarray(0, read)) ?? '', mark + read);
}

/** The character of Windows-1252 `byte` is. */
function oldCharacter(byte: number): string {
    return byte >= 0x80 && byte < 0xa0
        ? WINDOWS_1252.charAt(byte - 0x80)
        : String.fromCharCode(byte);
}

/** `bytes` after their mark of two, read as UTF-16 with the low byte first where `low` says so. */
function utf16(bytes: Uint8Array, low: boolean): string {
    const unit = (at: number): number =>
        low
            ? (bytes[at] ?? 0) | ((bytes[at + 1] ?? 0) << 8)
            : ((bytes[at] ?? 0) << 8) | (bytes[at + 1] ?? 0);
    const parts: string[] = [];
    for (let at = 2; at + 1 < bytes.length; at += 2) {
        const first = unit(at);
        const second = at + 3 < bytes.length ? unit(at + 2) : 0;
        if (first >= 0xd800 && first < 0xdc00 && second >= 0xdc00 && second < 0xe000) {
            parts.push(String.fromCharCode(first, second));
            at += 2;
        } else if (first >= 0xd800 && first < 0xe000) {
            throw notText(parts.join(''), at);
        } else {
            parts.push(String.fromCharCode(first));
        }
    }
    if (bytes.length % 2 === 1) {
        throw notText(parts.join(''), bytes.length - 1);
    }
    return parts.join('');
}

/** The refusal of a byte that is not text, at `at`, after `before` was read. */
function notText(before: string, at: number): CsvError {
    return new CsvError('not_text', { line: before.split('\n').length, at });
}

/**
 * Every row of `text`, cut at `delimiter` within `limits`, or the first alone where `first` says
 * so. A cell may be wrapped in double quotes, and then holds the delimiter, a line break or a
 * doubled quote as text. A quote opens a cell only at its very start: one further in is an inch
 * mark or a typing error, and is kept as written.
 */
function cut(text: string, delimiter: string, limits: Limits, first: boolean): Row[] {
    const found: Row[] = [];
    // The line the row starts on, and its cells so far.
    let [starts, cells]: [number, string[]] = [1, []];
    let cell = '';
    // Whether the reader is inside quotes, and whether this cell opened with one.
    let [quoted, opened] = [false, false];
    // The line, and the bytes of the row and of the cell so far.
    let [line, length, held] = [1, 0, 0];
    for (let at = 0; at < text.length;) {
        const point = text.codePointAt(at) ?? 0;
        const glyph = String.fromCodePoint(point);
        const width = widthOf(point);
        at += glyph.length;
        length += width;
        line += glyph === '\n' ? 1 : 0;
        if (quoted) {
            if (glyph === '"' && text[at] === '"') {
                // The second quote is taken with the first, and counts toward no row.
                [cell, held, at] = [`${cell}"`, held + 1, at + 1];
            } else if (glyph === '"') {
                quoted = false;
            } else {
                [cell, held] = [cell + glyph, held + width];
            }
        } else if (glyph === '"' && cell === '' && !opened) {
            [quoted, opened] = [true, true];
        } else if (glyph === delimiter || glyph === '\n') {
            if (glyph === '\n' && cell.endsWith('\r')) {
                [cell, held] = [cell.slice(0, -1), held - 1];
            }
            cells.push(cell);
            [cell, held, opened] = ['', 0, false];
            if (glyph === '\n') {
                found.push(new Row(starts, cells));
                if (first) {
                    return found;
                }
                [starts, cells, length] = [line, [], 0];
            }
        } else {
            [cell, held] = [cell + glyph, held + width];
        }
        if (found.length > limits.mostRows()) {
            throw new CsvError('too_many_rows', { most: limits.mostRows() });
        }
        if (length > limits.mostRowBytes()) {
            throw new CsvError('row_too_long', { line: starts, most: limits.mostRowBytes() });
        }
        if (held > limits.mostCellBytes()) {
            throw new CsvError('cell_too_long', { line: starts, most: limits.mostCellBytes() });
        }
    }
    if (quoted) {
        throw new CsvError('unclosed', { line: starts });
    }
    if (cell !== '' || cells.length > 0 || opened) {
        cells.push(cell);
        found.push(new Row(starts, cells));
    }
    if (found.length > limits.mostRows()) {
        throw new CsvError('too_many_rows', { most: limits.mostRows() });
    }
    return found;
}
