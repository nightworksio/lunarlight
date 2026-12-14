//! The constants the twin in TypeScript holds itself to, written into
//! `tables.json` for its tests to read: how a PKCS#12 bundle's keys are
//! derived and how many bytes it draws for each salt and IV, so that every
//! implementation writes the same bundle from the same bytes.

#![cfg(feature = "pkcs12")]

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{MOST_PKCS12_ITERATIONS, PKCS12_ITERATIONS, PKCS12_SALT_LENGTH};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "PKCS12": {
                "iterations": PKCS12_ITERATIONS,
                "most_iterations": MOST_PKCS12_ITERATIONS,
                "salt_length": PKCS12_SALT_LENGTH,
            },
        }))
        .unwrap();
}
