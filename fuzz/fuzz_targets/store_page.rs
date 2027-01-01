//! `lunarlight_store` reads any text as the cursor a stranger hands back for
//! the next page, as the name of an item another program may have written,
//! as the digits of an instant and as SQL, without stopping the process.
//!
//! Each has one spelling: what is read is written back as the text, so no
//! two names are one key. Every statement found in a text is a part of it,
//! and a parameter is numbered from what the text says alone.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_store::scan::{controls, numbered, statements};
use lunarlight_store::{Cursor, Dialect, due, names};

fuzz_target!(|text: &str| {
    if let Ok(cursor) = Cursor::read(text) {
        assert_eq!(cursor.expose(), text);
    }
    if let Some(key) = names::read(text) {
        assert_eq!(names::name(&key).expect("a key of some parts"), text);
    }
    if let Some(at) = due::instant(text) {
        assert_eq!(due::digits(at), text);
    }
    for dialect in [Dialect::Sqlite, Dialect::Postgres] {
        for statement in statements(text, dialect) {
            assert!(!statement.is_empty() && text.contains(statement));
            let _ = controls(statement, dialect);
        }
        let (written, named) = numbered(text, dialect);
        assert!(named.len() <= text.matches('$').count());
        if named.is_empty() {
            assert_eq!(written, text);
        }
    }
});
