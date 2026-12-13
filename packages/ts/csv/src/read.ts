// Cutting a file into rows of cells.

import {
    decoderOf,
    longerThan,
    lossy,
    textOf,
    trimmedWhiteEnd,
    utf8,
    validUpTo,
    widthOf,
} from '@nightworksio/lunarlight-bytes';

import { CsvError } from './error.ts';
import { Limits } from './limits.ts';
import type { Delimiter } from './write.ts';

/**
 * The delimiters a reading finds, in the order it prefers them: the comma of RFC 4180, the
 * semicolon of a spreadsheet whose decimal sign is the comma, the tab of "Unicode text", and the
 * pipe some exports use.
 */
export const DELIMITERS: readonly Delimiter[] = [',', ';', '\t', '|'];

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

/** Half of a surrogate pair without its other half, which is no character. */
const LONE = /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/;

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
        return this.#cells.every((cell) => trimmedWhiteEnd(cell) === '');
    }
}

/** The rows of a file, with the delimiter they were cut at and the encoding they were read in. */
export class Table {
    readonly #rows: readonly Row[];
    readonly #delimiter: Delimiter;
    readonly #encoding: Encoding;
    readonly #marked: boolean;

    /** @internal */
    constructor(rows: readonly Row[], delimiter: Delimiter, encoding: Encoding, marked: boolean) {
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
    delimiter(): Delimiter {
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
    readonly #delimiter: Delimiter | undefined;
    readonly #windows1252: boolean;

    /**
     * @throws {RangeError} where `delimiter` is none of the four a reading finds: a quote or a line
     *     end cuts nothing a reader can tell from a cell
     */
    constructor(limits: Limits = new Limits(), delimiter?: Delimiter, windows1252 = false) {
        if (delimiter !== undefined && !DELIMITERS.includes(delimiter)) {
            throw new RangeError('a delimiter is one of `,`, `;`, a tab and `|`');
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
     * @throws {RangeError} where it is none of the four a reading finds
     */
    delimiter(delimiter: Delimiter): Reading {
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
        const most = this.#limits.mostBytes();
        if (longerThan(text, most)) {
            throw new CsvError('too_large', { most });
        }
        const half = LONE.exec(text);
        if (half !== null) {
            const before = text.slice(0, half.index);
            throw new CsvError('not_text', {
                line: before.split('\n').length,
                at: utf8(before).length,
            });
        }
        const marked = text.startsWith(MARK);
        const [rows, delimiter] = this.#cut(marked ? text.slice(1) : text);
        return new Table(rows, delimiter, 'utf-8', marked);
    }

    /** The rows of `text`, and the delimiter they were cut at. */
    #cut(text: string): [Row[], Delimiter] {
        const delimiter = this.#delimiter ?? this.#found(text);
        return [cut(text, delimiter, this.#limits, false), delimiter];
    }

    /**
     * The delimiter under which the first row of `text` has the most cells. The first row is cut as
     * every row is, within the limit of a row and no other, and a first row that is refused under a
     * delimiter is no row under it.
     */
    #found(text: string): Delimiter {
        const all = Number.MAX_SAFE_INTEGER;
        const first = new Limits(all, all, this.#limits.mostRowBytes(), all, all, all);
        let [best, most]: [Delimiter, number] = [',', 1];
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
 * bytes that are not UTF-8 as Windows-1252. Nothing is replaced. Each is read by the runtime's own
 * decoder where it has one, which holds no copy of the text a character at a time; the bytes are
 * walked one by one only to say where a refused one is, or where a runtime has no such decoder.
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
        return [utf16(bytes, 'utf-16le'), 'utf-16le', true];
    }
    if (bytes[0] === 0xfe && bytes[1] === 0xff) {
        return [utf16(bytes, 'utf-16be'), 'utf-16be', true];
    }
    const mark = bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf ? 3 : 0;
    const body = bytes.subarray(mark);
    const text = textOf(body);
    if (text !== undefined) {
        return [text, 'utf-8', mark > 0];
    }
    if (windows1252) {
        return [decoderOf('windows-1252')?.decode(bytes) ?? oldText(bytes), 'windows-1252', false];
    }
    const read = validUpTo(body);
    throw notText(lossy(body.subarray(0, read)), mark + read);
}

/** `bytes` read as Windows-1252 a byte at a time. @internal */
export function oldText(bytes: Uint8Array): string {
    let text = '';
    for (const byte of bytes) {
        text +=
            byte >= 0x80 && byte < 0xa0
                ? WINDOWS_1252.charAt(byte - 0x80)
                : String.fromCodePoint(byte);
    }
    return text;
}

/**
 * `bytes` after their mark of two, read as UTF-16 in `encoding`'s byte order: by the runtime's
 * decoder, and where it refuses them or has none, walked a unit at a time to say where.
 */
function utf16(bytes: Uint8Array, encoding: 'utf-16le' | 'utf-16be'): string {
    try {
        const read = decoderOf(encoding)?.decode(bytes.subarray(2));
        if (read !== undefined) {
            return read;
        }
    } catch {
        // Half of a pair or of a unit: the walk says where.
    }
    return walked(bytes, encoding === 'utf-16le');
}

/**
 * `bytes` after their mark of two, read as UTF-16 with the low byte first where `low` says so, a
 * unit at a time, refusing half of a pair or of a unit where it is.
 */
function walked(bytes: Uint8Array, low: boolean): string {
    const unit = (at: number): number =>
        low
            ? Number(bytes[at]) | (Number(bytes[at + 1]) << 8)
            : (Number(bytes[at]) << 8) | Number(bytes[at + 1]);
    const parts: string[] = [];
    for (let at = 2; at + 1 < bytes.length; at += 2) {
        const first = unit(at);
        const second = at + 3 < bytes.length ? unit(at + 2) : 0;
        if (first >= 0xd800 && first < 0xdc00 && second >= 0xdc00 && second < 0xe000) {
            parts.push(String.fromCodePoint(0x10000 + ((first & 0x3ff) << 10) + (second & 0x3ff)));
            at += 2;
        } else if (first >= 0xd800 && first < 0xe000) {
            throw notText(parts.join(''), at);
        } else {
            parts.push(String.fromCodePoint(first));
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
 * mark or a typing error, and is kept as written. A `\r` outside quotes that a `\n` follows is the
 * row's line end, so it is no character of the cell and counts toward no bound; until the `\n`
 * comes it is held aside, and a `\r` that no `\n` follows is a character of its cell after all.
 */
function cut(text: string, delimiter: string, limits: Limits, first: boolean): Row[] {
    const state: Cutting = {
        found: [],
        starts: 1,
        cells: [],
        cell: '',
        quoted: false,
        opened: false,
        ending: false,
        line: 1,
        length: 0,
        held: 0,
        done: 0,
    };
    for (let at = 0; at < text.length;) {
        const point = Number(text.codePointAt(at));
        const glyph = String.fromCodePoint(point);
        const width = widthOf(point);
        at += glyph.length;
        state.length += width;
        if (glyph === '\n') {
            state.line += 1;
        }
        if (state.quoted) {
            at += quotedTaken(state, glyph, text[at], width);
        } else if (glyph === '"' && state.cell === '' && !state.opened) {
            [state.quoted, state.opened] = [true, true];
        } else if (glyph === delimiter || glyph === '\n') {
            if (cellEnded(state, glyph, limits) && first) {
                return state.found;
            }
        } else {
            [state.cell, state.held, state.ending] = [
                state.cell + glyph,
                state.held + width,
                glyph === '\r',
            ];
        }
        checked(state, limits);
    }
    return lastTaken(state, limits);
}

/** Where a {@link cut} is. */
interface Cutting {
    /** The rows found. */
    readonly found: Row[];
    /** The line the row starts on, and its cells so far. */
    starts: number;
    cells: string[];
    /** The cell so far. */
    cell: string;
    /**
     * Whether the reader is inside quotes, whether this cell opened with one, and whether the cell
     * ends in a `\r` outside quotes, which a `\n` would make the row's line end.
     */
    quoted: boolean;
    opened: boolean;
    ending: boolean;
    /** The line, the bytes of the row and of the cell so far, and the cells of the rows before. */
    line: number;
    length: number;
    held: number;
    done: number;
}

/** Refuses what `state` read so far where it passes a limit, a `\r` held aside not counted. */
function checked(state: Cutting, limits: Limits): void {
    const aside = state.ending ? 1 : 0;
    const { starts: line, cells } = state;
    if (state.found.length > limits.mostRows()) {
        throw new CsvError('too_many_rows', { most: limits.mostRows() });
    }
    if (state.length - aside > limits.mostRowBytes()) {
        throw new CsvError('row_too_long', { line, most: limits.mostRowBytes() });
    }
    if (state.held - aside > limits.mostCellBytes()) {
        throw new CsvError('cell_too_long', { line, most: limits.mostCellBytes() });
    }
    if (cells.length > limits.mostCells()) {
        throw new CsvError('too_many_cells', { line, most: limits.mostCells() });
    }
    if (state.done + cells.length > limits.mostFileCells()) {
        throw new CsvError('too_many_file_cells', { most: limits.mostFileCells() });
    }
}

/**
 * Takes `glyph`, `width` bytes inside quotes, into the cell, `next` the character after it: the
 * code units past `next` it takes with it, one where it is a doubled quote.
 */
function quotedTaken(
    state: Cutting,
    glyph: string,
    next: string | undefined,
    width: number,
): number {
    state.ending = false;
    if (glyph !== '"') {
        [state.cell, state.held] = [state.cell + glyph, state.held + width];
        return 0;
    }
    if (next === '"') {
        // The second quote is taken with the first, and counts toward no row.
        [state.cell, state.held] = [`${state.cell}"`, state.held + 1];
        return 1;
    }
    state.quoted = false;
    return 0;
}

/**
 * Ends the cell at `glyph`, the delimiter or a line end outside quotes, and at a line end its row:
 * whether a row was found.
 */
function cellEnded(state: Cutting, glyph: string, limits: Limits): boolean {
    const row = glyph === '\n';
    state.cells.push(row && state.ending ? state.cell.slice(0, -1) : state.cell);
    [state.cell, state.held, state.opened, state.ending] = ['', 0, false, false];
    if (!row) {
        return false;
    }
    // The line end counts toward no row: the row it ends is held to its cells.
    state.length = 0;
    checked(state, limits);
    state.done += state.cells.length;
    state.found.push(new Row(state.starts, state.cells));
    [state.starts, state.cells] = [state.line, []];
    return true;
}

/** The rows `state` found, with the row the text ends in, which no line end ends. */
function lastTaken(state: Cutting, limits: Limits): Row[] {
    if (state.quoted) {
        throw new CsvError('unclosed', { line: state.starts });
    }
    // A `\r` that ends the text is a character of its cell.
    state.ending = false;
    checked(state, limits);
    if (state.cell !== '' || state.cells.length > 0 || state.opened) {
        state.cells.push(state.cell);
        state.held = 0;
        checked(state, limits);
        state.found.push(new Row(state.starts, state.cells));
    }
    if (state.found.length > limits.mostRows()) {
        throw new CsvError('too_many_rows', { most: limits.mostRows() });
    }
    return state.found;
}
