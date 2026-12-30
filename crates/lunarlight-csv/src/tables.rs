//! The bounds, the signs and the kinds the twins in other languages hold
//! themselves to, written into `tables.json` for their tests to read: each
//! kind with what it says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{DELIMITERS, Kind, Limits, MARK, SIGNS};

#[test]
fn the_tables_are_the_constants() {
    let kinds = [
        Kind::TooLarge { most: 0 },
        Kind::NotText,
        Kind::Unclosed,
        Kind::TooManyRows { most: 0 },
        Kind::RowTooLong { most: 0 },
        Kind::TooManyCells { most: 0 },
        Kind::TooManyFileCells { most: 0 },
        Kind::CellTooLong { most: 0 },
    ]
    .map(|kind| json!([kind.name(), kind.what().to_string()]));
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "DELIMITERS": DELIMITERS.map(String::from),
            "KINDS": kinds,
            "MARK": MARK,
            "MOST_BYTES": limits.most_bytes(),
            "MOST_CELL_BYTES": limits.most_cell_bytes(),
            "MOST_CELLS": limits.most_cells(),
            "MOST_FILE_CELLS": limits.most_file_cells(),
            "MOST_ROW_BYTES": limits.most_row_bytes(),
            "MOST_ROWS": limits.most_rows(),
            "SIGNS": SIGNS.map(String::from),
        }))
        .unwrap();
}
