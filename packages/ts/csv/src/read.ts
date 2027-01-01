// Cutting a file into rows of cells.

import {
    longerThan,
    thrownAs,
    trimmedWhiteEnd,
    utf8,
    widthOf,
} from '@nightworksio/lunarlight-shared';
import { DecodeError, type Decoded, Decoding, type Encoding } from '@nightworksio/lunarlight-lines';

import { CsvError, type Kind, decodeRefused } from './error.ts';
import { Limits } from './limits.ts';
import type { Delimiter } from './write.ts';

/**
 * The delimiters a reading finds, in the order it prefers them: the comma of RFC 4180, the
 * semicolon of a spreadsheet whose decimal sign is the comma, the tab of "Unicode text", and the
 * pipe some exports use.
 */
export const DELIMITERS: readonly Delimiter[] = [',', ';', '\t', '|'];

/**
 * `delimiter`, where it is one of {@link DELIMITERS}.
 *
 * @throws {RangeError} where it is none of them
 */
export function checkedDelimiter(delimiter: Delimiter): Delimiter {
    if (!DELIMITERS.includes(delimiter)) {
        throw new RangeError('a delimiter is one of `,`, `;`, a tab and `|`');
    }
    return delimiter;
}

/** The byte order mark, as text. */
const MARK = '\ufeff';

/** Half of a surrogate pair without its other half, which is no character. */
const LONE = /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/;

/** One row of a file: the line it starts on, and its cells. Inspected, it shows neither. */
export class Row {
    readonly #line: number;
    readonly #cells: string[];

    /** @internal */
    constructor(line: number, cells: string[]) {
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
        this.#limits = limits;
        this.#delimiter = delimiter === undefined ? undefined : checkedDelimiter(delimiter);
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
     *     {@link Reading.text} refuses, each at the byte of `bytes` the row was read from
     */
    read(bytes: Uint8Array): Table {
        const decoded = this.#decoded(bytes);
        const [rows, delimiter] = this.#cut(decoded.text(), (at) => decoded.sourceOffset(at));
        return new Table(rows, delimiter, decoded.encoding(), decoded.marked());
    }

    /**
     * The text the file `bytes` hold is read as, before it is cut into rows, its byte order mark
     * left out: for a reader that looks at the text itself, as one that tells a file's format by
     * how it starts.
     *
     * @throws {CsvError} for more bytes than are read, or bytes that are not text
     */
    decode(bytes: Uint8Array): string {
        return this.#decoded(bytes).text();
    }

    /**
     * `bytes` read as text through `lines`: UTF-16 in the byte order its mark says, UTF-8 without
     * its mark, and where the reading says so, bytes that are not UTF-8 as Windows-1252. Nothing is
     * replaced, and a refusal counts its line at `\n`, as every other refusal of a file does.
     */
    #decoded(bytes: Uint8Array): Decoded {
        const most = this.#limits.mostBytes();
        const decoding = new Decoding(most).utf16().ends('newline');
        try {
            return (this.#windows1252 ? decoding.windows1252() : decoding).decode(bytes);
        } catch (error) {
            // A decoding refuses bytes with a `DecodeError` and throws nothing else.
            throw decodeRefused(thrownAs(error, DecodeError), bytes, most);
        }
    }

    /**
     * The rows of `text`, read already, its byte order mark left out.
     *
     * @throws {CsvError} for a text of more bytes of UTF-8 than are read, at the limit, or that
     *     holds half of a surrogate pair, at that half; a quoted cell that never closes; and each
     *     other limit the text passes, at the start of the row that passes it, a byte one of the
     *     text's UTF-8 with its byte order mark
     */
    text(text: string): Table {
        const most = this.#limits.mostBytes();
        if (longerThan(text, most)) {
            throw new CsvError('too_large', utf8(text), most, most);
        }
        const half = LONE.exec(text);
        if (half !== null) {
            const before = text.slice(0, half.index);
            throw new CsvError('not_text', before.split('\n').length, utf8(before).length);
        }
        const marked = text.startsWith(MARK);
        // The mark is three bytes of UTF-8, before every row.
        const mark = marked ? 3 : 0;
        const [rows, delimiter] = this.#cut(marked ? text.slice(1) : text, (at) => mark + at);
        return new Table(rows, delimiter, 'utf-8', marked);
    }

    /**
     * The rows of `text`, and the delimiter they were cut at, a refusal at the byte of the file
     * `placed` says the byte of the text's UTF-8 a row starts at was read from.
     */
    #cut(text: string, placed: (at: number) => number): [Row[], Delimiter] {
        const delimiter = this.#delimiter ?? this.#found(text);
        return [cut(text, delimiter, this.#limits, false, placed), delimiter];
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
                count = cut(text, delimiter, first, true, (at) => at)[0]?.cells().length ?? 0;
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
 * Every row of `text`, cut at `delimiter` within `limits`, or the first alone where `first` says
 * so. A cell may be wrapped in double quotes, and then holds the delimiter, a line break or a
 * doubled quote as text. A quote opens a cell only at its very start: one further in is an inch
 * mark or a typing error, and is kept as written. A `\r` outside quotes that a `\n` follows is the
 * row's line end, so it is no character of the cell and counts toward no bound; until the `\n`
 * comes it is held aside, and a `\r` that no `\n` follows is a character of its cell after all.
 * A refusal is at the byte of the file `placed` says the byte of the text's UTF-8 a row starts at
 * was read from.
 */
function cut(
    text: string,
    delimiter: string,
    limits: Limits,
    first: boolean,
    placed: (at: number) => number,
): Row[] {
    const state: Cutting = {
        found: [],
        last: [0, 1],
        placed,
        start: 0,
        offset: 0,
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
        state.offset += width;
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
    /**
     * Where the last row found starts, the byte of the text's UTF-8 and its line: the row that
     * passes the limit of rows, where one does.
     */
    last: readonly [number, number];
    /** The byte of the file the byte of the text's UTF-8 a row starts at was read from. */
    readonly placed: (at: number) => number;
    /** The byte of the text's UTF-8 the row starts at, and the bytes read so far. */
    start: number;
    offset: number;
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

/** Where the row `state` is in starts: the byte of the text's UTF-8, and its line. */
function here(state: Cutting): readonly [number, number] {
    return [state.start, state.starts];
}

/**
 * The refusal of `kind`, `most` the limit passed, at the row that starts where `at` and `line` say:
 * the byte of the text's UTF-8, and its line.
 */
function refusal(
    state: Cutting,
    kind: Kind,
    most: number | undefined,
    [at, line]: readonly [number, number],
): CsvError {
    return new CsvError(kind, line, state.placed(at), most);
}

/** Refuses what `state` read so far where it passes a limit, a `\r` held aside not counted. */
function checked(state: Cutting, limits: Limits): void {
    const aside = state.ending ? 1 : 0;
    const { cells } = state;
    if (state.found.length > limits.mostRows()) {
        throw refusal(state, 'too_many_rows', limits.mostRows(), state.last);
    }
    if (state.length - aside > limits.mostRowBytes()) {
        throw refusal(state, 'row_too_long', limits.mostRowBytes(), here(state));
    }
    if (state.held - aside > limits.mostCellBytes()) {
        throw refusal(state, 'cell_too_long', limits.mostCellBytes(), here(state));
    }
    if (cells.length > limits.mostCells()) {
        throw refusal(state, 'too_many_cells', limits.mostCells(), here(state));
    }
    if (state.done + cells.length > limits.mostFileCells()) {
        throw refusal(state, 'too_many_file_cells', limits.mostFileCells(), here(state));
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
        // The second quote is taken with the first, and counts toward no row, though it is a byte
        // of the text.
        [state.cell, state.held, state.offset] = [
            `${state.cell}"`,
            state.held + 1,
            state.offset + 1,
        ];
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
    state.last = here(state);
    state.found.push(new Row(state.starts, state.cells));
    // The next row starts at the byte after the line end.
    [state.starts, state.cells, state.start] = [state.line, [], state.offset];
    return true;
}

/** The rows `state` found, with the row the text ends in, which no line end ends. */
function lastTaken(state: Cutting, limits: Limits): Row[] {
    if (state.quoted) {
        throw refusal(state, 'unclosed', undefined, here(state));
    }
    // A `\r` that ends the text is a character of its cell.
    state.ending = false;
    checked(state, limits);
    if (state.cell !== '' || state.cells.length > 0 || state.opened) {
        state.cells.push(state.cell);
        state.held = 0;
        checked(state, limits);
        state.last = here(state);
        state.found.push(new Row(state.starts, state.cells));
    }
    if (state.found.length > limits.mostRows()) {
        throw refusal(state, 'too_many_rows', limits.mostRows(), state.last);
    }
    return state.found;
}
