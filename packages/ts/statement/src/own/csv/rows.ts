// A bank's delimited file cut into rows of cells, as the csv package cuts it, within the
// statement's limits of a line, the lines and a field.

import { CsvError, Limits, Reading, type Row } from '@nightworksio/lunarlight-csv';

import type { Held } from '../limit.ts';
import {
    fieldTooLong,
    lineTooLong,
    malformed,
    notText,
    tooLarge,
    tooManyLines,
} from '../refused.ts';
import type { StatementError } from '../../error.ts';

/**
 * The rows of `text`, its cells cut at `delimiter`. The file was held to its bytes before it was
 * decoded, so the text is not held to them again: Windows-1252 decodes into more bytes than it was.
 */
export function rows(text: string, delimiter: string, limits: Held): readonly Row[] {
    const held = new Limits(Number.MAX_SAFE_INTEGER, limits.lines, limits.line, limits.field);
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
        case 'too_large':
            return tooLarge(most);
        case 'not_text':
            return notText();
    }
}
