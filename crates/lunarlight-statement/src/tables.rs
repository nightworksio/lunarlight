//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the years a reader reads in
//! and the limits a file is held to where its caller sets none.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Limits, Options};

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "EARLIEST_YEAR": Options::EARLIEST_YEAR,
            "LATEST_YEAR": Options::LATEST_YEAR,
            "LIMITS": {
                "bytes": limits.most_bytes(),
                "line": limits.most_line(),
                "lines": limits.most_lines(),
                "field": limits.most_field(),
                "cells": limits.most_cells(),
                "file_cells": limits.most_file_cells(),
                "entries": limits.most_entries(),
                "depth": limits.most_depth(),
            },
        }))
        .unwrap();
}
