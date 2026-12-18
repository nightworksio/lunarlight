//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the most bytes of a control
//! frame's payload, and the most bytes of one message a handshake reads
//! where it says nothing.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::Handshake;
use crate::frame::CONTROL;

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "CONTROL": CONTROL,
            "MESSAGE": Handshake::MESSAGE,
        }))
        .unwrap();
}
