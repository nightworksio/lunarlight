// The refusals of the package's own reader, worded as the Rust crate words them. Each says where
// the reader stopped, by a line counted from one or by a limit, and nothing the file holds.

import { StatementError } from '../error.ts';

export const tooLarge = (limit: number): StatementError =>
    new StatementError(
        'too_large',
        `the file is larger than ${limit} ${limit === 1 ? 'byte' : 'bytes'}`,
    );
export const lineTooLong = (line: number, limit: number): StatementError =>
    new StatementError(
        'line_too_long',
        `line ${line} is longer than ${limit} ${limit === 1 ? 'byte' : 'bytes'}`,
    );
export const tooManyLines = (limit: number): StatementError =>
    new StatementError(
        'too_many_lines',
        `the file has more than ${limit} ${limit === 1 ? 'line' : 'lines'}`,
    );
export const fieldTooLong = (line: number, limit: number): StatementError =>
    new StatementError(
        'field_too_long',
        `the field ending on line ${line} is longer than ${limit} ${limit === 1 ? 'byte' : 'bytes'}`,
    );
export const tooManyCells = (line: number, limit: number): StatementError =>
    new StatementError(
        'too_many_cells',
        `the row on line ${line} has more than ${limit} ${limit === 1 ? 'cell' : 'cells'}`,
    );
export const tooManyFileCells = (limit: number): StatementError =>
    new StatementError(
        'too_many_file_cells',
        `the file has more than ${limit} ${limit === 1 ? 'cell' : 'cells'}`,
    );
export const tooManyEntries = (limit: number): StatementError =>
    new StatementError(
        'too_many_entries',
        `the file holds more than ${limit} ${limit === 1 ? 'entry' : 'entries'}`,
    );
export const tooDeep = (limit: number): StatementError =>
    new StatementError(
        'too_deep',
        `the XML nests deeper than ${limit} ${limit === 1 ? 'element' : 'elements'}`,
    );
export const notText = (): StatementError =>
    new StatementError('not_text', 'the file is not text in the encoding its format uses');
export const dtd = (line: number): StatementError =>
    new StatementError('dtd', `line ${line} declares a document type`);
export const entity = (line: number): StatementError =>
    new StatementError('entity', `line ${line} refers to an entity XML does not define`);
export const notThisFormat = (): StatementError =>
    new StatementError('not_this_format', 'the file is not the format it was read as');
export const malformed = (line: number): StatementError =>
    new StatementError('malformed', `line ${line} is not shaped as the format requires`);
export const badTotal = (line: number): StatementError =>
    new StatementError(
        'bad_total',
        `the totals on line ${line} are not those of the records before it`,
    );
export const badAmount = (line: number): StatementError =>
    new StatementError('bad_amount', `the amount on line ${line} is not a number`);
export const amountOutOfRange = (line: number): StatementError =>
    new StatementError('amount_out_of_range', `the amount on line ${line} is too large`);
export const badDate = (line: number): StatementError =>
    new StatementError('bad_date', `the date on line ${line} is not a day`);
export const badCurrency = (line: number): StatementError =>
    new StatementError('bad_currency', `the currency on line ${line} is not three letters`);
export const badDirection = (line: number): StatementError =>
    new StatementError(
        'bad_direction',
        `line ${line} does not say whether the money came in or went out`,
    );
export const noAccount = (line: number): StatementError =>
    new StatementError('no_account', `the entry on line ${line} comes before any account is named`);
export const noCurrency = (line: number): StatementError =>
    new StatementError(
        'no_currency',
        `the entry on line ${line} comes before any currency is stated`,
    );
export const noDate = (line: number): StatementError =>
    new StatementError('no_date', `the entry on line ${line} states no day`);
export const missingColumn = (name: string): StatementError =>
    new StatementError('missing_column', `the header has no \`${name}\` column`);
export const duplicateColumn = (): StatementError =>
    new StatementError('duplicate_column', 'the header names a column twice');
export const raggedRow = (line: number): StatementError =>
    new StatementError('ragged_row', `the row on line ${line} is not as wide as the header`);
export const unknownEvent = (line: number): StatementError =>
    new StatementError(
        'unknown_event',
        `the row on line ${line} is of an event the profile does not know`,
    );
export const unsupportedLanguage = (): StatementError =>
    new StatementError(
        'unsupported_language',
        'the header matches no language the reader has a profile for',
    );

/**
 * What is wrong with one value, before the reader that holds the line number turns it into a
 * refusal: the parsers of amounts and dates are handed a cell and know nothing of where it stood.
 */
export class Flaw {
    static readonly AMOUNT: Flaw = new Flaw(badAmount);
    static readonly OUT_OF_RANGE: Flaw = new Flaw(amountOutOfRange);
    static readonly DATE: Flaw = new Flaw(badDate);

    readonly at: (line: number) => StatementError;

    private constructor(at: (line: number) => StatementError) {
        this.at = at;
    }
}

/** `read`, or the refusal of its flaw on `line`. */
export function sure<T>(read: T | Flaw, line: number): T {
    if (read instanceof Flaw) {
        throw read.at(line);
    }
    return read;
}

/** `read`, or nothing where it has a flaw. */
export function ok<T>(read: T | Flaw): T | undefined {
    return read instanceof Flaw ? undefined : read;
}
