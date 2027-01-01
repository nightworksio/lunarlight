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
            "LIMITS": {
                "bytes": limits.most_bytes(),
                "cell_bytes": limits.most_cell_bytes(),
                "cells": limits.most_cells(),
                "file_cells": limits.most_file_cells(),
                "row_bytes": limits.most_row_bytes(),
                "rows": limits.most_rows(),
            },
            "MARK": MARK,
            "SIGNS": SIGNS.map(String::from),
        }))
        .unwrap();
}
