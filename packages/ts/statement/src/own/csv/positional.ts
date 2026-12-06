// Reading a CSV that names no columns, by where each fact stands.

import * as amount from '../amount.ts';
import { type Told, admit, admitEntries } from '../ceiling.ts';
import * as date from '../date.ts';
import { type Building, type Open, entry, note, party } from '../model.ts';
import { currency as named } from '../money.ts';
import { badCurrency, noDate, notThisFormat, ok, raggedRow, sure } from '../refused.ts';
import { collapse, decode, stated, trim } from '../text.ts';
import { Filed } from './filed.ts';
import { type Row, blank, cell, rows } from './rows.ts';

/** A profile of a CSV by the places of its columns, counted from zero. */
export interface Positional {
    readonly delimiter: string;
    /** The first cells of a header row some exports of it open with, or none. */
    readonly header: readonly string[];
    /** How many cells a row may have. */
    readonly widths: readonly number[];
    readonly datePattern: string;
    readonly booked: number;
    readonly valueDate: number | undefined;
    readonly ownAccount: number | undefined;
    readonly account: number | undefined;
    readonly name: number | undefined;
    readonly currency: number | undefined;
    /** The currency of a row that names none. */
    readonly fallback: string;
    readonly amount: number;
    readonly decimal: string;
    readonly reference: number | undefined;
    readonly description: readonly number[];
    /** What the export wraps a description in, inside its quotes. */
    readonly wrapper: string | undefined;
}

function unwrapped(profile: Positional, written: string): string {
    const trimmed = trim(written);
    const { wrapper } = profile;
    return wrapper !== undefined &&
        trimmed.length >= 2 * wrapper.length &&
        trimmed.startsWith(wrapper) &&
        trimmed.endsWith(wrapper)
        ? trimmed.slice(wrapper.length, -wrapper.length)
        : trimmed;
}

function headed(profile: Positional, row: Row): boolean {
    return (
        profile.header.length > 0 &&
        row.cells.length >= profile.header.length &&
        profile.header.every((name, at) => trim(cell(row, at)) === name)
    );
}

/** Whether `first` is the first row of an export of `profile`. */
export function recognises(profile: Positional, first: Row): boolean {
    const day = date.patterned(profile.datePattern, trim(cell(first, profile.booked)));
    const figure = amount.exact(cell(first, profile.amount), profile.decimal, profile.fallback);
    const row =
        profile.widths.includes(first.cells.length) &&
        ok(day) !== undefined &&
        ok(figure) !== undefined;
    return headed(profile, first) || row;
}

function booked(profile: Positional, row: Row): [string | undefined, Building] {
    const { line } = row;
    const told = (column: number | undefined) =>
        column === undefined ? undefined : stated(cell(row, column));
    const day = (column: number) => {
        const written = stated(cell(row, column));
        return written === undefined
            ? undefined
            : sure(date.patterned(profile.datePattern, written), line);
    };
    const on = day(profile.booked);
    if (on === undefined) {
        throw noDate(line);
    }
    const written = told(profile.currency);
    const currency = written === undefined ? profile.fallback : named(written);
    if (currency === undefined) {
        throw badCurrency(line);
    }
    const made = entry(
        on,
        sure(amount.exact(cell(row, profile.amount), profile.decimal, currency), line),
    );
    made.value_date =
        (profile.valueDate === undefined ? undefined : day(profile.valueDate)) ?? null;
    made.counterparty = party(told(profile.name), told(profile.account), undefined);
    const described = profile.description
        .map((column) => collapse(unwrapped(profile, cell(row, column))))
        .filter((part) => part !== '');
    made.remittance = stated(described.join(' / ')) ?? null;
    made.bank_reference = told(profile.reference) ?? null;
    for (const [at, written] of row.cells.entries()) {
        note(made, `column_${String(at).padStart(2, '0')}`, written);
    }
    return [told(profile.ownAccount), made];
}

/** Every statement of the CSV `bytes`, read by `profile`. */
export function read(profile: Positional, bytes: Uint8Array, { ceilings }: Told): Open[] {
    admit(ceilings, bytes);
    const found = rows(decode(bytes), profile.delimiter, ceilings).filter((row) => !blank(row));
    const [first] = found;
    const body = first !== undefined && headed(profile, first) ? found.slice(1) : found;
    const opening = body[0];
    const wide = opening !== undefined && profile.widths.includes(opening.cells.length);
    if (!wide && (body === found || body.length > 0)) {
        throw notThisFormat();
    }
    const filed = new Filed();
    for (const [count, row] of body.entries()) {
        admitEntries(ceilings, count + 1);
        if (!profile.widths.includes(row.cells.length)) {
            throw raggedRow(row.line);
        }
        filed.file(...booked(profile, row));
    }
    return filed.finish();
}
