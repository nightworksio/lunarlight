// A bank's delimited file cut into rows of cells, as the csv package cuts it, within the
// statement's limits of a line, the lines and a field.

import { CsvError, type Delimiter, Limits, Reading, type Row } from '@nightworksio/lunarlight-csv';

import type { Held } from '../limit.ts';
import {
    fieldTooLong,
    lineTooLong,
    malformed,
    notText,
    tooLarge,
    tooManyCells,
    tooManyFileCells,
    tooManyLines,
} from '../refused.ts';
import type { StatementError } from '../../error.ts';

/**
 * The rows of `text`, its cells cut at `delimiter`. The file was held to its bytes before it was
 * decoded, so the text is not held to them again: Windows-1252 decodes into more bytes than it was.
 */
export function rows(text: string, delimiter: Delimiter, limits: Held): readonly Row[] {
    // A limit past what a number holds exactly is no limit a text can reach.
    const most = (limit: number): number => Math.min(limit, Number.MAX_SAFE_INTEGER);
    const held = new Limits(
        Number.MAX_SAFE_INTEGER,
        most(limits.lines),
        most(limits.line),
        most(limits.field),
        most(limits.cells),
        most(limits.file_cells),
    );
    try {
        return new Reading(held, delimiter).text(text).rows();
    } catch (error) {
        throw error instanceof CsvError ? refused(error) : error;
    }
}

/** `error` as the kind this package names it: a line, the lines and a field are a row, the rows and a cell. */
export function refused(error: CsvError): StatementError {
    const [line, most] = [error.line ?? 0, error.most ?? 0];
    switch (error.kind) {
        case 'unclosed':
            return malformed(line);
        case 'row_too_long':
            return lineTooLong(line, most);
        case 'too_many_rows':
            return tooManyLines(most);
        case 'cell_too_long':
            return fieldTooLong(line, most);
        case 'too_many_cells':
            return tooManyCells(line, most);
        case 'too_many_file_cells':
            return tooManyFileCells(most);
        case 'too_large':
            return tooLarge(most);
        case 'not_text':
            return notText();
    }
}
