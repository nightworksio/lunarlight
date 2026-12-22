//! The sets the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read: each set of bytes a
//! percent-encoding keeps, as the ASCII characters it keeps, in their
//! order.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::percent::Kept;

/// The ASCII characters `kept` keeps, in their order.
fn characters(kept: Kept) -> String {
    (0..=0x7f_u8)
        .filter(|byte| kept.keeps(*byte))
        .map(char::from)
        .collect()
}

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "KEPT_FORM": characters(Kept::FORM),
            "KEPT_UNRESERVED": characters(Kept::UNRESERVED),
        }))
        .unwrap();
}
