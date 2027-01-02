//! `lunarlight_sql` reads any text as the cursor of a page, without stopping
//! the process, and takes only what it signed.
//!
//! The cursor of any values is read back as the values, for its own query
//! alone. Any other text is refused, and so is a cursor with one character
//! of it changed.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::SharedKey;
use lunarlight_secret::Secret;
use lunarlight_sql::{Keyset, Value};

#[derive(Debug, Arbitrary)]
enum Held {
    Null,
    Integer(i64),
    Text(String),
    Bytes(Vec<u8>),
}

#[derive(Debug, Arbitrary)]
struct Case {
    written: String,
    values: Vec<Held>,
    at: usize,
}

fn keyset(query: &str) -> Keyset {
    let key = SharedKey::new(Secret::new(vec![7; 32])).expect("a key");
    Keyset::new(key, query, 20, 100)
}

fuzz_target!(|case: Case| {
    let notes = keyset("notes");
    assert!(notes.read::<Vec<Value>>(&case.written).is_err());

    let values: Vec<Value> = case
        .values
        .into_iter()
        .map(|held| match held {
            Held::Null => Value::Null,
            Held::Integer(number) => Value::Integer(number),
            Held::Text(text) => Value::Text(text),
            Held::Bytes(bytes) => Value::Bytes(bytes),
        })
        .collect();
    let Ok(cursor) = notes.cursor(values.clone()) else {
        return;
    };
    assert!(
        notes
            .read::<Vec<Value>>(&cursor)
            .is_ok_and(|read| read == values)
    );
    assert!(keyset("drafts").read::<Vec<Value>>(&cursor).is_err());
    let at = case.at % cursor.len();
    let other = if cursor.as_bytes()[at] == b'A' {
        "B"
    } else {
        "A"
    };
    let mut changed = cursor;
    changed.replace_range(at..=at, other);
    assert!(notes.read::<Vec<Value>>(&changed).is_err());
});
