// What a statement is, as the module writes it. Every field is there, and `null` where the file
// states nothing.

/** The formats there are, by the name they have in every language. */
export type Format =
    | 'camt052'
    | 'camt053'
    | 'camt054'
    | 'mt940'
    | 'coda'
    | 'paypal-csv'
    | 'asn-csv'
    | 'ing-nl-csv'
    | 'n26-csv'
    | 'revolut-csv';

/**
 * An amount in whole minor units of its currency, signed: money out is negative. It is never more
 * than fifteen digits, so a number holds it exactly.
 */
export interface Money {
    readonly minor: number;
    /** The ISO 4217 code, in capitals. */
    readonly currency: string;
}

export interface Account {
    readonly number: string;
    readonly currency: string | null;
}

/** A balance on a day, written `YYYY-MM-DD`. */
export interface Balance {
    readonly amount: Money;
    readonly date: string;
}

export interface Counterparty {
    readonly name: string | null;
    readonly account: string | null;
    readonly bic: string | null;
}

/** One movement of the account. */
export interface Entry {
    readonly booked: string;
    readonly value_date: string | null;
    readonly amount: Money;
    /** Stated apart from the amount's sign, because an amount of zero has none. */
    readonly direction: 'credit' | 'debit';
    /** What the account moved by, where it differs from the amount. */
    readonly settled: Money | null;
    readonly counterparty: Counterparty | null;
    readonly remittance: string | null;
    readonly end_to_end_id: string | null;
    readonly bank_reference: string | null;
    readonly kind: string | null;
    /** The fields the file states that have no place above, by their name in the file. */
    readonly raw: Readonly<Record<string, string>>;
}

/** What was read and is worth knowing, in this order where a statement has several. */
export type Remark =
    | 'closing_unreadable'
    | { readonly not_booked: { readonly count: number } }
    | { readonly orphaned: { readonly count: number } }
    | { readonly unsettled: { readonly lines: readonly number[] } }
    | { readonly unreadable: { readonly lines: readonly number[] } };

export interface Statement {
    readonly account: Account | null;
    readonly id: string | null;
    readonly sequence: string | null;
    readonly period: { readonly from: string; readonly to: string } | null;
    readonly opening: Balance | null;
    readonly closing: Balance | null;
    readonly entries: readonly Entry[];
    readonly remarks: readonly Remark[];
}

/**
 * Whether a statement adds up. A statement that does not is read all the same, and the difference,
 * which is what would have to be added to its entries, is part of the answer.
 */
export type Check =
    | 'balanced'
    | { readonly unchecked: 'no_opening' | 'no_closing' | 'currencies' | 'out_of_range' }
    | { readonly unbalanced: { readonly difference: Money } };

/** A file read whole: its format, its statements in the order of the file, and the check of each. */
export interface Read {
    readonly format: Format;
    readonly statements: readonly Statement[];
    readonly checks: readonly Check[];
}

/** Why a file cannot be read, by the name it has in every language. */
export type Kind =
    | 'too_large'
    | 'line_too_long'
    | 'too_many_lines'
    | 'field_too_long'
    | 'too_many_cells'
    | 'too_many_file_cells'
    | 'too_many_entries'
    | 'too_deep'
    | 'unreadable'
    | 'not_text'
    | 'dtd'
    | 'entity'
    | 'not_this_format'
    | 'malformed'
    | 'bad_total'
    | 'bad_amount'
    | 'amount_out_of_range'
    | 'bad_date'
    | 'bad_currency'
    | 'bad_direction'
    | 'no_account'
    | 'no_currency'
    | 'no_date'
    | 'missing_column'
    | 'duplicate_column'
    | 'ragged_row'
    | 'unknown_event'
    | 'unsupported_language';
