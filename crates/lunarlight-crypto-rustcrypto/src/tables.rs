//! The constants the twin in TypeScript holds itself to, written into
//! `tables.json` for its tests to read: how many times a private scalar is
//! drawn, so that every implementation draws the same key from the same
//! bytes, and the sizes and the exponent of an RSA key that is drawn; and
//! how a PKCS#12 bundle's keys are derived, the fewest iterations it is
//! written with by default, and how many bytes it draws for each salt and
//! IV, so that every implementation writes the same
//! bundle from the same bytes, and within what bounds one is read, so that
//! every implementation reads the same ones.

#![cfg(feature = "pkcs12")]

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{
    FLOOR_PKCS12_ITERATIONS, MOST_PKCS12_BAGS, MOST_PKCS12_BYTES, MOST_PKCS12_DEPTH,
    MOST_PKCS12_ITERATIONS, MOST_PKCS12_READ_ITERATIONS, MOST_SCALAR_DRAWS, PKCS12_ITERATIONS,
    PKCS12_SALT_LENGTH, RSA_DRAWN_BITS, RSA_DRAWN_EXPONENT,
};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "DRAWN": {
                "most_scalar_draws": MOST_SCALAR_DRAWS,
                "rsa_bits": RSA_DRAWN_BITS,
                "rsa_exponent": RSA_DRAWN_EXPONENT,
            },
            "PKCS12": {
                "floor_iterations": FLOOR_PKCS12_ITERATIONS,
                "iterations": PKCS12_ITERATIONS,
                "most_bags": MOST_PKCS12_BAGS,
                "most_bytes": MOST_PKCS12_BYTES,
                "most_depth": MOST_PKCS12_DEPTH,
                "most_iterations": MOST_PKCS12_ITERATIONS,
                "most_read_iterations": MOST_PKCS12_READ_ITERATIONS,
                "salt_length": PKCS12_SALT_LENGTH,
            },
        }))
        .unwrap();
}
