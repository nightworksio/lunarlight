/**
 * Reading a bank's export: camt.052, camt.053 and camt.054, MT940, CODA, and the CSV exports of
 * PayPal, ASN, ING, N26 and Revolut. Each statement comes with its self-check: whether its opening
 * balance and its entries give its closing balance.
 *
 * The reader is the Rust crate's, built as the wasm module, and this package has no reader of its
 * own: hand the module to {@link useWasm} before anything is read. The Rust and PHP implementations
 * answer the same cases, in `vectors/statement/`.
 */

export {
    type Ceilings,
    type Options,
    StatementError,
    detect,
    read,
    useWasm,
    whyNot,
} from './read.ts';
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
