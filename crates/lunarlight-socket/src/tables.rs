//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the most bytes of a control
//! frame's payload, and the most bytes of one message a handshake reads
//! where it says nothing.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::Handshake;
use crate::frame::MOST_CONTROL_BYTES;

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "MOST_CONTROL_BYTES": MOST_CONTROL_BYTES,
            "MESSAGE": Handshake::MESSAGE,
        }))
        .unwrap();
}
