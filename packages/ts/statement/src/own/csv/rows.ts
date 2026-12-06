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
    const found: Row[] = [];
    let row: Row = { line: 1, cells: [] };
    let cell = '';
    // Whether the reader is inside quotes, and whether this cell opened with one.
    let [quoted, opened] = [false, false];
    let [line, length, held] = [1, 0, 0];
    const glyphs = Array.from(text);
    for (let at = 0; at < glyphs.length; at++) {
        const glyph = String(glyphs[at]);
        length += bytesOf(glyph);
        if (glyph === '\n') {
            line++;
        }
        if (quoted) {
            if (glyph === '"' && glyphs[at + 1] === '"') {
                cell += '"';
                held++;
                at++;
            } else if (glyph === '"') {
                quoted = false;
            } else {
                cell += glyph;
                held += bytesOf(glyph);
            }
        } else if (glyph === '"' && cell === '' && !opened) {
            [quoted, opened] = [true, true];
        } else if (glyph === delimiter || glyph === '\n') {
            if (glyph === '\n' && cell.endsWith('\r')) {
                cell = cell.slice(0, -1);
            }
            row.cells.push(cell);
            [cell, held, opened] = ['', 0, false];
            if (glyph === '\n') {
                found.push(row);
                row = { line, cells: [] };
                length = 0;
            }
        } else {
            cell += glyph;
            held += bytesOf(glyph);
        }
        if (found.length > ceilings.lines) {
            throw tooManyLines(ceilings.lines);
        }
        if (length > ceilings.line) {
            throw lineTooLong(row.line, ceilings.line);
        }
        if (held > ceilings.field) {
            throw fieldTooLong(row.line, ceilings.field);
        }
    }
    if (quoted) {
        throw malformed(row.line);
    }
    if (cell !== '' || row.cells.length > 0 || opened) {
        row.cells.push(cell);
        found.push(row);
    }
    if (found.length > ceilings.lines) {
        throw tooManyLines(ceilings.lines);
    }
    return found;
}
