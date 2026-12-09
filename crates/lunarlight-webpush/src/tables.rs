//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the bounds of what is read
//! from a stranger, and of what a request asks a push service, so that no
//! implementation takes what another refuses.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{
    MOST_ANSWER_BYTES, MOST_ENDPOINT_BYTES, MOST_SUBSCRIPTION_BYTES, MOST_TOPIC_CHARS, MOST_TTL,
};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "MOST_ANSWER_BYTES": MOST_ANSWER_BYTES,
            "MOST_ENDPOINT_BYTES": MOST_ENDPOINT_BYTES,
            "MOST_SUBSCRIPTION_BYTES": MOST_SUBSCRIPTION_BYTES,
            "MOST_TOPIC_CHARS": MOST_TOPIC_CHARS,
            "MOST_TTL": MOST_TTL,
        }))
        .unwrap();
}
