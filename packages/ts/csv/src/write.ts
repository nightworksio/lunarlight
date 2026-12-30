// Writing rows a spreadsheet opens as text.

import { wellFormed } from '@nightworksio/lunarlight-shared';

import { guarded } from './guard.ts';
import { checkedDelimiter, DELIMITERS } from './read.ts';

/**
 * The byte order mark, written first, that makes Excel read a file as UTF-8: without it, Excel
 * reads one as the encoding of the computer's locale.
 */
export const MARK = '\ufeff';

/**
 * The delimiter a writer cuts cells with: one that every spreadsheet reads and a reading finds:
 * `,`, RFC 4180's; `;`, which a spreadsheet whose decimal sign is the comma reads; a tab; `|`.
 */
export type Delimiter = ',' | ';' | '\t' | '|';

/** What makes a cell quoted: a quote, a line end, or any delimiter a reader may cut at. */
const QUOTED = new RegExp(`["\r\n${DELIMITERS.join('')}]`);

/**
 * Writes rows of cells as CSV that a spreadsheet opens as text. Each cell is guarded where a
 * spreadsheet would run it as a formula, and quoted where it holds a quote, a line end or any
 * delimiter a reader may cut at, or starts with a byte order mark, its quotes doubled, so that it
 * reads back whole whichever delimiter the reader finds. A row ends with `\r\n`.
 */
export class Writer {
    readonly #delimiter: Delimiter;

    /**
     * A writer that cuts cells with `delimiter`, a comma unless it says otherwise.
     *
     * @throws {RangeError} where `delimiter` is none of the four a reading finds
     */
    constructor(delimiter: Delimiter = ',') {
        this.#delimiter = checkedDelimiter(delimiter);
    }

    /** The same writer, cutting cells with `delimiter`. */
    delimiter(delimiter: Delimiter): Writer {
        return new Writer(delimiter);
    }

    /**
     * `text` as one cell: guarded, and quoted where it must be. A cell that starts with a byte order
     * mark is quoted too: as the first cell of a file it would be read as the file's own mark and
     * left out, and in quotes it is a character of its cell. Half a character, which a string of
     * JavaScript may hold and no UTF-8 can, is written as U+FFFD, the character the file's UTF-8
     * holds in its place, so that the cell reads back as it is written.
     */
    cell(text: string): string {
        const safe = guarded(wellFormed(text));
        const quoted = safe.startsWith(MARK) || QUOTED.test(safe);
        return quoted ? `"${safe.replaceAll('"', '""')}"` : safe;
    }

    /**
     * `cells` as one row, each written as {@link Writer.cell} writes it, ended with `\r\n`. A row of
     * no cells is an empty line, which a reader reads as a row of one empty cell.
     */
    row(cells: Iterable<string>): string {
        return `${Array.from(cells, (cell) => this.cell(cell)).join(this.#delimiter)}\r\n`;
    }
}
