//! `lunarlight_textmark` reads any text without stopping the process, and
//! what it says of one is true of it: each mark and each fault is a range of
//! the text on its characters, in the order they begin, each name is one a
//! text may be marked by, and what is plain is read again as itself with
//! nothing found.
//!
//! A text that is marked reads back with the name around what it was, and is
//! plain what it was; a name that is refused is one of nothing or one too
//! long.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_textmark::{MOST_NAME, mark, read};

fuzz_target!(|input: (String, String)| {
    let (text, name) = input;
    let reading = read(&text);
    let mut last = 0;
    for mark in reading.marks() {
        assert!((1..=MOST_NAME).contains(&mark.name().len()));
        assert!(mark.range().start >= last, "marks are in their order");
        last = mark.range().start;
        assert!(text.get(mark.range()).is_some());
        assert!(reading.plain().get(mark.plain()).is_some());
    }
    for fault in reading.faults() {
        assert!(text.get(fault.range()).is_some());
    }

    let Ok(marked) = mark(&text, &name) else {
        assert!(name.is_empty() || name.len() > MOST_NAME);
        return;
    };
    let again = read(&marked);
    assert_eq!(again.plain(), reading.plain(), "marking changes no text");
    assert!(
        again.marks().iter().any(|mark| mark.name() == name),
        "the name is read back"
    );
});
