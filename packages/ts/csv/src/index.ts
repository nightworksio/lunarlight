/**
 * CSV read from the bytes a person or a tool exports, and written so that a spreadsheet opens it as
 * text, as the Rust crate `lunarlight-csv` reads and writes it; the shared vectors in
 * `vectors/csv` hold both to that.
 */

export { CsvError, KINDS, type Place, type Reason, says } from './error.ts';
export { SIGNS, guarded, unguarded } from './guard.ts';
export {
    Limits,
    MOST_BYTES,
    MOST_CELL_BYTES,
    MOST_CELLS,
    MOST_FILE_CELLS,
    MOST_ROW_BYTES,
    MOST_ROWS,
} from './limits.ts';
export { DELIMITERS, type Encoding, Reading, Row, Table } from './read.ts';
export { type Delimiter, MARK, Writer } from './write.ts';
