//! `lunarlight_problem` reads any text as a project's index of its errors
//! without stopping the process, and an index it read is the one it writes.
//!
//! An index may take its own place exactly where it may take that of none,
//! and its page has a heading for each code.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_problem::index::Index;

fuzz_target!(|text: &str| {
    let Ok(index) = Index::read(text) else {
        return;
    };
    let again = Index::read(&index.to_string()).expect("what is written reads");
    assert_eq!(again, index);
    let page = index.page();
    for entry in index.codes() {
        assert!(page.contains(&format!("\n## `{}`\n", entry.code)));
    }
    if index.clone().after(&index).is_ok() {
        assert!(index.clone().after(&Index::default()).is_ok());
    }
});
