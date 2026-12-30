use lunarlight_testkit::tables::Tables;
use serde_json::json;

use super::*;
use crate::testing::head;

#[test]
fn every_file_names_the_one_version() {
    for (name, file) in [
        ("alphabetic", include_str!("../data/alphabetic.txt")),
        ("lowercase", include_str!("../data/lowercase.txt")),
        ("numeric", include_str!("../data/numeric.txt")),
        ("white-space", include_str!("../data/white-space.txt")),
        ("marks", include_str!("../data/marks.txt")),
        ("word", include_str!("../data/word.txt")),
        ("small-letters", include_str!("../data/small-letters.txt")),
        ("graphemes", include_str!("../data/graphemes.txt")),
        (
            "grapheme-break-test",
            include_str!("../data/grapheme-break-test.txt"),
        ),
        ("width", include_str!("../data/width.txt")),
        ("escaped", include_str!("../data/escaped.txt")),
        ("idna", include_str!("../data/idna.txt")),
        ("uts46", include_str!("../data/uts46.txt")),
    ] {
        assert_eq!(head(file), format!("{name} unicode {UNICODE}"));
    }
}

#[test]
fn the_script_that_writes_the_files_names_the_same_version() {
    let script = include_str!("../data/regenerate.py");
    assert!(script.contains(&format!("\nUNICODE = \"{UNICODE}\"\n")));
}

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({ "UNICODE": UNICODE }))
        .unwrap();
}
