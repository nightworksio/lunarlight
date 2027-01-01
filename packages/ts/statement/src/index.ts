/**
 * Reading a bank's export: camt.052, camt.053 and camt.054, MT940, CODA, and the CSV exports of
 * PayPal, ASN, ING, N26 and Revolut. Each statement comes with its self-check: whether its opening
 * balance and its entries give its closing balance.
 *
 * This package reads every format itself. The Rust crate's reader, built as the wasm module, answers
 * the same and sooner: hand the module to {@link useWasm} and it reads instead. The Rust crate and
 * the PHP extension answer the same cases, in `vectors/statement/`.
 */

export { type Limits, type Options, StatementError, detect, read } from './read.ts';
export type {
    Account,
    Balance,
    Check,
    Counterparty,
    Entry,
    Format,
    Kind,
    Money,
    Read,
    Remark,
    Statement,
} from './statement.ts';
export { VERSION, requireWasm, useWasm, whyNot } from './wasm.ts';
export { ModuleRequired } from '@nightworksio/lunarlight-handoff';
