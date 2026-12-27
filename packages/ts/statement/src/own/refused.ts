// The refusals of the package's own reader, worded as the Rust crate words them. Each says where
// the reader stopped, by a line counted from one or by a limit, and nothing the file holds.

import type { Detail } from '@nightworksio/lunarlight-handoff';

import { StatementError } from '../error.ts';
import * as messages from '../messages.ts';
import type { Kind } from '../statement.ts';

export const tooLarge = (limit: number): StatementError =>
    new StatementError('too_large', messages.kindTooLarge(limit));
export const lineTooLong = (line: number, limit: number): StatementError =>
    new StatementError('line_too_long', messages.kindLineTooLong(line, limit));
export const tooManyLines = (limit: number): StatementError =>
    new StatementError('too_many_lines', messages.kindTooManyLines(limit));
export const fieldTooLong = (line: number, limit: number): StatementError =>
    new StatementError('field_too_long', messages.kindFieldTooLong(line, limit));
export const tooManyCells = (line: number, limit: number): StatementError =>
    new StatementError('too_many_cells', messages.kindTooManyCells(line, limit));
export const tooManyFileCells = (limit: number): StatementError =>
    new StatementError('too_many_file_cells', messages.kindTooManyFileCells(limit));
export const tooManyEntries = (limit: number): StatementError =>
    new StatementError('too_many_entries', messages.kindTooManyEntries(limit));
export const tooDeep = (limit: number): StatementError =>
    new StatementError('too_deep', messages.kindTooDeep(limit));
export const unreadable = (reason: string): StatementError =>
    new StatementError('unreadable', messages.kindUnreadable(reason));
export const notText = (): StatementError => new StatementError('not_text', messages.kindNotText());
export const dtd = (line: number): StatementError =>
    new StatementError('dtd', messages.kindDtd(line));
export const entity = (line: number): StatementError =>
    new StatementError('entity', messages.kindEntity(line));
export const notThisFormat = (): StatementError =>
    new StatementError('not_this_format', messages.kindNotThisFormat());
export const malformed = (line: number): StatementError =>
    new StatementError('malformed', messages.kindMalformed(line));
export const badTotal = (line: number): StatementError =>
    new StatementError('bad_total', messages.kindBadTotal(line));
export const badAmount = (line: number): StatementError =>
    new StatementError('bad_amount', messages.kindBadAmount(line));
export const amountOutOfRange = (line: number): StatementError =>
    new StatementError('amount_out_of_range', messages.kindAmountOutOfRange(line));
export const badDate = (line: number): StatementError =>
    new StatementError('bad_date', messages.kindBadDate(line));
export const badCurrency = (line: number): StatementError =>
    new StatementError('bad_currency', messages.kindBadCurrency(line));
export const badDirection = (line: number): StatementError =>
    new StatementError('bad_direction', messages.kindBadDirection(line));
export const noAccount = (line: number): StatementError =>
    new StatementError('no_account', messages.kindNoAccount(line));
export const noCurrency = (line: number): StatementError =>
    new StatementError('no_currency', messages.kindNoCurrency(line));
export const noDate = (line: number): StatementError =>
    new StatementError('no_date', messages.kindNoDate(line));
export const missingColumn = (name: string): StatementError =>
    new StatementError('missing_column', messages.kindMissingColumn(name));
export const duplicateColumn = (): StatementError =>
    new StatementError('duplicate_column', messages.kindDuplicateColumn());
export const raggedRow = (line: number): StatementError =>
    new StatementError('ragged_row', messages.kindRaggedRow(line));
export const unknownEvent = (line: number): StatementError =>
    new StatementError('unknown_event', messages.kindUnknownEvent(line));
export const unsupportedLanguage = (): StatementError =>
    new StatementError('unsupported_language', messages.kindUnsupportedLanguage());

/** What the sentence of a refusal holds, each by its name there. */
interface Values {
    readonly line: number;
    readonly limit: number;
    readonly name: string;
    readonly reason: string;
}

/** The refusal of each kind, by the values its sentence holds. */
const REFUSALS: Readonly<Record<Kind, (values: Values) => StatementError>> = {
    too_large: ({ limit }) => tooLarge(limit),
    line_too_long: ({ line, limit }) => lineTooLong(line, limit),
    too_many_lines: ({ limit }) => tooManyLines(limit),
    field_too_long: ({ line, limit }) => fieldTooLong(line, limit),
    too_many_cells: ({ line, limit }) => tooManyCells(line, limit),
    too_many_file_cells: ({ limit }) => tooManyFileCells(limit),
    too_many_entries: ({ limit }) => tooManyEntries(limit),
    too_deep: ({ limit }) => tooDeep(limit),
    unreadable: ({ reason }) => unreadable(reason),
    not_text: notText,
    dtd: ({ line }) => dtd(line),
    entity: ({ line }) => entity(line),
    not_this_format: notThisFormat,
    malformed: ({ line }) => malformed(line),
    bad_total: ({ line }) => badTotal(line),
    bad_amount: ({ line }) => badAmount(line),
    amount_out_of_range: ({ line }) => amountOutOfRange(line),
    bad_date: ({ line }) => badDate(line),
    bad_currency: ({ line }) => badCurrency(line),
    bad_direction: ({ line }) => badDirection(line),
    no_account: ({ line }) => noAccount(line),
    no_currency: ({ line }) => noCurrency(line),
    no_date: ({ line }) => noDate(line),
    missing_column: ({ name }) => missingColumn(name),
    duplicate_column: duplicateColumn,
    ragged_row: ({ line }) => raggedRow(line),
    unknown_event: ({ line }) => unknownEvent(line),
    unsupported_language: unsupportedLanguage,
};

/**
 * The refusal of `kind`, whose sentence holds what `detail` says by name, as the wasm module hands
 * both over, or nothing where the kind is none of the reader's.
 */
export function refusal(kind: string, detail: Detail): StatementError | undefined {
    const { line, limit, name, reason } = detail;
    const refused = (REFUSALS as Partial<Record<string, (values: Values) => StatementError>>)[kind];
    return refused?.({
        line: Number(line),
        limit: Number(limit),
        name: String(name),
        reason: String(reason),
    });
}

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
