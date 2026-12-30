//! The words of each vendor, written into `tables.json` for the twins'
//! tests to read: each word with the name of what it means.

use lunarlight_testkit::tables::Tables;
use serde_json::{Map, Value, json};

use crate::google;

#[test]
fn the_tables_are_the_constants() {
    let words: Map<String, Value> = google::WORDS
        .iter()
        .map(|&(word, meaning)| (word.to_owned(), json!(meaning.name())))
        .collect();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({ "GOOGLE": words }))
        .unwrap();
}
