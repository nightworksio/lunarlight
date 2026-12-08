// Cutting a delimited file into rows of cells. A cell may be wrapped in double quotes, and then holds
// the delimiter, a line break or a doubled quote as text. A quote opens a cell only at its very
// start: one further in is an inch mark or a typing error, and is kept as written.

import type { Held } from '../ceiling.ts';
import { fieldTooLong, lineTooLong, malformed, tooManyLines } from '../refused.ts';
import { bytesOf, trim } from '../text.ts';

/** A row: the line it starts on, and its cells. */
export interface Row {
    readonly line: number;
    readonly cells: string[];
}

/** Whether every cell of `row` is blank. */
export function blank(row: Row): boolean {
    return row.cells.every((cell) => trim(cell) === '');
}

/** The cell at `index`, or the empty text where the row is shorter. */
export function cell(row: Row, index: number): string {
    return row.cells[index] ?? '';
}

/** The rows of `text`, its cells cut at `delimiter`, held to the ceilings. */
export function rows(text: string, delimiter: string, ceilings: Held): Row[] {
    const cutter = new Cutter(delimiter, ceilings);
    const glyphs = Array.from(text);
    let at = 0;
    while (at < glyphs.length) {
        // A doubled quote inside quotes is read at once, both of its glyphs.
        at += cutter.read(String(glyphs[at]), glyphs[at + 1]) ? 2 : 1;
        cutter.held();
    }
    return cutter.ended();
}

/** What reads a delimited text a glyph at a time, into rows of cells. */
class Cutter {
    readonly #delimiter: string;
    readonly #ceilings: Held;
    readonly #found: Row[] = [];
    #row: Row = { line: 1, cells: [] };
    #cell = '';
    /** Whether the reader is inside quotes. */
    #quoted = false;
    /** Whether this cell opened with a quote. */
    #opened = false;
    #line = 1;
    /** The bytes of the line so far. */
    #length = 0;
    /** The bytes of the cell so far. */
    #held = 0;

    constructor(delimiter: string, ceilings: Held) {
        this.#delimiter = delimiter;
        this.#ceilings = ceilings;
    }

    /** Reads `glyph`, which `next` follows, and says whether `next` was read with it. */
    read(glyph: string, next: string | undefined): boolean {
        this.#length += bytesOf(glyph);
        if (glyph === '\n') {
            this.#line++;
        }
        if (this.#quoted) {
            return this.#inQuotes(glyph, next);
        }
        if (glyph === '"' && this.#cell === '' && !this.#opened) {
            [this.#quoted, this.#opened] = [true, true];
        } else if (glyph === this.#delimiter || glyph === '\n') {
            this.#cut(glyph === '\n');
        } else {
            this.#add(glyph);
        }
        return false;
    }

    /** Throws where what is read so far passes a ceiling. */
    held(): void {
        if (this.#found.length > this.#ceilings.lines) {
            throw tooManyLines(this.#ceilings.lines);
        }
        if (this.#length > this.#ceilings.line) {
            throw lineTooLong(this.#row.line, this.#ceilings.line);
        }
        if (this.#held > this.#ceilings.field) {
            throw fieldTooLong(this.#row.line, this.#ceilings.field);
        }
    }

    /** The rows, once the text has ended: a quote left open is malformed. */
    ended(): Row[] {
        if (this.#quoted) {
            throw malformed(this.#row.line);
        }
        if (this.#cell !== '' || this.#row.cells.length > 0 || this.#opened) {
            this.#row.cells.push(this.#cell);
            this.#found.push(this.#row);
        }
        if (this.#found.length > this.#ceilings.lines) {
            throw tooManyLines(this.#ceilings.lines);
        }
        return this.#found;
    }

    /** Reads `glyph` inside quotes, and says whether `next` was read with it, as a doubled quote. */
    #inQuotes(glyph: string, next: string | undefined): boolean {
        if (glyph === '"' && next === '"') {
            this.#cell += '"';
            this.#held++;
            return true;
        }
        if (glyph === '"') {
            this.#quoted = false;
        } else {
            this.#add(glyph);
        }
        return false;
    }

    #add(glyph: string): void {
        this.#cell += glyph;
        this.#held += bytesOf(glyph);
    }

    /** Ends the cell, and the row with it where the line `ends`. */
    #cut(ends: boolean): void {
        if (ends && this.#cell.endsWith('\r')) {
            this.#cell = this.#cell.slice(0, -1);
        }
        this.#row.cells.push(this.#cell);
        [this.#cell, this.#held, this.#opened] = ['', 0, false];
        if (ends) {
            this.#found.push(this.#row);
            this.#row = { line: this.#line, cells: [] };
            this.#length = 0;
        }
    }
}
