// The one model every format is read into, as a reader builds it. A reader adds nothing the file
// did not state: a field a format has no place for is nothing, never a guess, and what a format
// states that the model has no field for is kept by name in `raw`.

import type { Account, Balance, Counterparty, Money, Remark, Statement } from '../statement.ts';
import type { Day } from './date.ts';
import { trim } from './text.ts';

/** An entry as a reader builds it, its `raw` a map until it is written. */
export interface Building {
    booked: Day;
    value_date: Day | null;
    amount: Money;
    direction: 'credit' | 'debit';
    settled: Money | null;
    counterparty: Counterparty | null;
    remittance: string | null;
    end_to_end_id: string | null;
    bank_reference: string | null;
    kind: string | null;
    raw: Map<string, string>;
}

/** A statement as a reader builds it. */
export interface Open {
    account: Account | null;
    id: string | null;
    sequence: string | null;
    period: { readonly from: Day; readonly to: Day } | null;
    opening: Balance | null;
    closing: Balance | null;
    entries: Building[];
    remarks: Remark[];
}

/** A statement that states nothing yet. */
export function statement(): Open {
    return {
        account: null,
        id: null,
        sequence: null,
        period: null,
        opening: null,
        closing: null,
        entries: [],
        remarks: [],
    };
}

/** An entry booked on `booked` for `amount`, its direction the amount's sign. */
export function entry(booked: Day, amount: Money): Building {
    return {
        booked,
        value_date: null,
        amount,
        direction: amount.minor < 0 ? 'debit' : 'credit',
        settled: null,
        counterparty: null,
        remittance: null,
        end_to_end_id: null,
        bank_reference: null,
        kind: null,
        raw: new Map(),
    };
}

/** An entry like `entry`, with a `raw` of its own. */
export function copied(entry: Building): Building {
    return { ...entry, raw: new Map(entry.raw) };
}

/** Keeps `value` in `raw` under `name`, trimmed, where it holds anything. */
export function note(entry: Building, name: string, value: string): void {
    const trimmed = trim(value);
    if (trimmed !== '') {
        entry.raw.set(name, trimmed);
    }
}

/** What `entry` moved the account by: what it settled where it says, and otherwise its amount. */
export function moved(entry: { readonly amount: Money; readonly settled: Money | null }): Money {
    return entry.settled ?? entry.amount;
}

/** A counterparty, or nothing where it names nothing. */
export function party(
    name: string | undefined,
    account: string | undefined,
    bic: string | undefined,
): Counterparty | null {
    return name === undefined && account === undefined && bic === undefined
        ? null
        : { name: name ?? null, account: account ?? null, bic: bic ?? null };
}

/**
 * `open` as it is answered: its entries' `raw` an object whose keys are in the order of their
 * bytes, as the Rust crate writes it.
 */
export function written(open: Open): Statement {
    return {
        ...open,
        entries: open.entries.map((entry) => ({
            ...entry,
            raw: Object.fromEntries(
                Array.from(entry.raw).sort(([one], [other]) => byPoints(one, other)),
            ),
        })),
    };
}

/** The order of two texts by their code points, which is the order of their bytes in UTF-8. */
function byPoints(one: string, other: string): number {
    const [a, b] = [Array.from(one), Array.from(other)];
    for (let at = 0; at < Math.min(a.length, b.length); at++) {
        const difference = Number(a[at]?.codePointAt(0)) - Number(b[at]?.codePointAt(0));
        if (difference !== 0) {
            return difference;
        }
    }
    return a.length - b.length;
}
