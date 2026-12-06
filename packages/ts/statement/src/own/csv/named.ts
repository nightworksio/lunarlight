// Reading a CSV whose first row names its columns, by a profile that says which column holds what.

import type { Money } from '../../statement.ts';
import * as amount from '../amount.ts';
import { type Told, admit, admitEntries } from '../ceiling.ts';
import * as date from '../date.ts';
import { type Building, type Open, entry, note, party } from '../model.ts';
import { currency as named, directed, money } from '../money.ts';
import {
    amountOutOfRange,
    badAmount,
    badCurrency,
    badDirection,
    duplicateColumn,
    missingColumn,
    noDate,
    notThisFormat,
    raggedRow,
    sure,
} from '../refused.ts';
import { collapse, decode, stated, trim, words } from '../text.ts';
import { Filed } from './filed.ts';
import { type Row, blank, cell, rows } from './rows.ts';

/** Where the amounts of a row stand. */
export type Amounts =
    /** One column, signed. */
    | { readonly signed: string }
    /** A column for money out and one for money in, one of them filled. */
    | { readonly debit: string; readonly credit: string }
    /** One column, unsigned, and one that says which way it went. */
    | {
          readonly amount: string;
          readonly indicator: string;
          readonly out: string;
          readonly into: string | undefined;
      };

/** A profile of a CSV that names its columns. */
export interface Named {
    readonly delimiter: string;
    /** The columns whose names tell this export from another. */
    readonly signature: readonly string[];
    readonly date: string;
    readonly datePattern: string;
    readonly valueDate: string | undefined;
    readonly amounts: Amounts;
    readonly decimal: string;
    /** The currency of every row, or the column that names it. */
    readonly currency: { readonly fixed: string } | { readonly column: string };
    readonly fee: string | undefined;
    readonly description: readonly string[];
    readonly name: string | undefined;
    readonly account: string | undefined;
    readonly ownAccount: string | undefined;
    readonly reference: string | undefined;
    readonly kind: string | undefined;
    /** The column that says whether a row is booked, and the states that say it is. */
    readonly state: readonly [string, readonly string[]] | undefined;
}

/** A header as it is matched: without its white space, and in small letters. */
function normal(header: string): string {
    return words(header).join('').toLowerCase();
}

class Columns {
    readonly names: readonly string[];

    constructor(names: readonly string[]) {
        this.names = names;
    }

    find(name: string): number | undefined {
        const at = this.names.indexOf(normal(name));
        return at < 0 ? undefined : at;
    }

    index(name: string): number {
        const at = this.find(name);
        if (at === undefined) {
            throw missingColumn(name);
        }
        return at;
    }

    optional(name: string | undefined): number | undefined {
        return name === undefined ? undefined : this.index(name);
    }

    doubled(): boolean {
        const named = this.names.filter((name) => name !== '');
        return new Set(named).size !== named.length;
    }
}

type Figures =
    | { readonly signed: number }
    | { readonly debit: number; readonly credit: number }
    | {
          readonly amount: number;
          readonly indicator: number;
          readonly out: string;
          readonly into: string | undefined;
      };

/** Where each fact of `profile` stands in a file whose header is `header`. */
class Layout {
    readonly date: number;
    readonly valueDate: number | undefined;
    readonly figures: Figures;
    readonly currency: number | undefined;
    readonly fee: number | undefined;
    readonly description: readonly number[];
    readonly name: number | undefined;
    readonly account: number | undefined;
    readonly ownAccount: number | undefined;
    readonly reference: number | undefined;
    readonly kind: number | undefined;
    readonly state: number | undefined;

    readonly profile: Named;
    readonly headers: readonly string[];

    constructor(profile: Named, headers: readonly string[], columns: Columns) {
        this.profile = profile;
        this.headers = headers;
        const { amounts } = profile;
        this.figures =
            'signed' in amounts
                ? { signed: columns.index(amounts.signed) }
                : 'debit' in amounts
                  ? { debit: columns.index(amounts.debit), credit: columns.index(amounts.credit) }
                  : {
                        amount: columns.index(amounts.amount),
                        indicator: columns.index(amounts.indicator),
                        out: amounts.out.toLowerCase(),
                        into: amounts.into?.toLowerCase(),
                    };
        this.currency =
            'column' in profile.currency ? columns.index(profile.currency.column) : undefined;
        this.date = columns.index(profile.date);
        this.valueDate = columns.optional(profile.valueDate);
        this.fee = columns.optional(profile.fee);
        this.description = profile.description.map((column) => columns.index(column));
        this.name = columns.optional(profile.name);
        this.account = columns.optional(profile.account);
        this.ownAccount = columns.optional(profile.ownAccount);
        this.reference = columns.optional(profile.reference);
        this.kind = columns.optional(profile.kind);
        this.state = columns.optional(profile.state?.[0]);
    }

    amount(row: Row, currency: string): Money {
        const { line } = row;
        const figure = (column: number) =>
            sure(amount.loose(cell(row, column), this.profile.decimal, currency), line);
        const { figures } = this;
        if ('signed' in figures) {
            return figure(figures.signed);
        }
        if ('debit' in figures) {
            const filled = (column: number) =>
                stated(cell(row, column)) === undefined ? undefined : figure(column);
            const [debit, credit] = [filled(figures.debit), filled(figures.credit)];
            const [out, into] = [Math.abs(debit?.minor ?? 0), Math.abs(credit?.minor ?? 0)];
            // A row with both filled says the money went both ways, and a row with neither says
            // nothing happened.
            if ((out !== 0 && into !== 0) || (debit === undefined && credit === undefined)) {
                throw badAmount(line);
            }
            const moved = money(into - out, currency);
            if (moved === undefined) {
                throw amountOutOfRange(line);
            }
            return moved;
        }
        const says = trim(cell(row, figures.indicator)).toLowerCase();
        const out = says === figures.out;
        if (!out && figures.into !== undefined && says !== figures.into) {
            throw badDirection(line);
        }
        return directed(figure(figures.amount), out);
    }

    entry(row: Row): [string | undefined, Building | undefined] {
        const { line } = row;
        const told = (column: number | undefined) =>
            column === undefined ? undefined : stated(cell(row, column));
        const own = told(this.ownAccount);
        const state = told(this.state);
        if (
            this.profile.state !== undefined &&
            state !== undefined &&
            !this.profile.state[1].includes(state)
        ) {
            return [own, undefined];
        }
        const day = (column: number) => {
            const written = stated(cell(row, column));
            return written === undefined
                ? undefined
                : sure(date.patterned(this.profile.datePattern, written), line);
        };
        const on = day(this.date);
        if (on === undefined) {
            throw noDate(line);
        }
        const { currency: denomination } = this.profile;
        const currency =
            'fixed' in denomination ? denomination.fixed : named(told(this.currency) ?? '');
        if (currency === undefined) {
            throw badCurrency(line);
        }
        const figure = this.amount(row, currency);
        const made = entry(on, figure);
        made.value_date = (this.valueDate === undefined ? undefined : day(this.valueDate)) ?? null;
        const fee = told(this.fee);
        if (fee !== undefined) {
            const charged = sure(amount.loose(fee, this.profile.decimal, currency), line);
            const moved = money(figure.minor - charged.minor, currency);
            if (moved === undefined) {
                throw amountOutOfRange(line);
            }
            made.settled = charged.minor === 0 ? null : moved;
        }
        made.counterparty = party(told(this.name), told(this.account), undefined);
        const described = this.description.flatMap((column) => {
            const part = told(column);
            return part === undefined ? [] : [collapse(part)];
        });
        made.remittance = stated(described.join(' / ')) ?? null;
        made.bank_reference = told(this.reference) ?? null;
        made.kind = told(this.kind) ?? null;
        for (const [at, header] of this.headers.entries()) {
            const written = row.cells[at];
            if (written !== undefined) {
                note(made, trim(header), written);
            }
        }
        return [own, made];
    }
}

/** Whether `header` is the header of an export of `profile`. */
export function recognises(profile: Named, header: Row): boolean {
    const columns = new Columns(header.cells.map(normal));
    return (
        profile.signature.length > 0 &&
        profile.signature.every((name) => columns.find(name) !== undefined)
    );
}

/** Every statement of the CSV `bytes`, read by `profile`. */
export function read(profile: Named, bytes: Uint8Array, { ceilings }: Told): Open[] {
    admit(ceilings, bytes);
    const found = rows(decode(bytes), profile.delimiter, ceilings).filter((row) => !blank(row));
    const [header, ...body] = found;
    if (header === undefined) {
        throw notThisFormat();
    }
    const columns = new Columns(header.cells.map(normal));
    if (!profile.signature.every((name) => columns.find(name) !== undefined)) {
        throw notThisFormat();
    }
    if (columns.doubled()) {
        throw duplicateColumn();
    }
    const layout = new Layout(profile, header.cells, columns);
    const filed = new Filed();
    for (const [count, row] of body.entries()) {
        admitEntries(ceilings, count + 1);
        if (row.cells.length !== header.cells.length) {
            throw raggedRow(row.line);
        }
        filed.file(...layout.entry(row));
    }
    return filed.finish();
}
