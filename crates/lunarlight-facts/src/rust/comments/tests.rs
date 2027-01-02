//! The walk that finds Rust's comments, at the edges of what may hold a
//! `//` or a `/*` and open none.

use super::*;
use crate::CommentKind::{Block, Doc, Line};

/// Each comment of `source`: what is written, what it is, and the mark that
/// opens its text.
fn found(source: &str) -> Vec<(&str, CommentKind, &str)> {
    let each = |comment: Found| {
        let written = source.get(comment.bytes).unwrap_or_default();
        (written, comment.kind, comment.marks.0)
    };
    comments(source).into_iter().map(each).collect()
}

/// The comments of `source`, written as they are, where each is a line
/// comment.
fn lines(source: &str) -> Vec<&str> {
    let found = found(source);
    assert!(found.iter().all(|(_, kind, _)| *kind == Line), "{found:?}");
    found.into_iter().map(|(written, ..)| written).collect()
}

#[test]
fn each_kind_of_comment_is_told_by_its_marks() {
    let source = "/// a\n//// b\n//! c\n/** d */\n/*** e */\n/**/\n/*! f */\n/* g */\n// h";
    assert_eq!(
        found(source),
        [
            ("/// a", Doc, "///"),
            ("//// b", Line, "//"),
            ("//! c", Doc, "//!"),
            ("/** d */", Doc, "/**"),
            ("/*** e */", Block, "/*"),
            ("/**/", Block, "/*"),
            ("/*! f */", Doc, "/*!"),
            ("/* g */", Block, "/*"),
            ("// h", Line, "//"),
        ]
    );
    let marks: Vec<_> = comments("/* a */ // b")
        .into_iter()
        .map(|comment| comment.marks.1)
        .collect();
    assert_eq!(marks, ["*/", ""]);
}

#[test]
fn a_block_nests_and_one_never_closed_runs_to_the_end() {
    let source = "/* a /* b */ c */ x */ /* d /* e */";
    assert_eq!(
        found(source),
        [
            ("/* a /* b */ c */", Block, "/*"),
            ("/* d /* e */", Block, "/*"),
        ]
    );
}

#[test]
fn a_line_comment_ends_before_its_line_end() {
    assert_eq!(lines("// a\r\nb // c\n// d"), ["// a\r", "// c", "// d"]);
    assert_eq!(lines("a / b // c"), ["// c"]);
}

#[test]
fn a_string_opens_no_comment() {
    assert_eq!(lines(r#"let a = "// b /* c"; // d"#), ["// d"]);
    assert_eq!(lines(r#"let a = "\" // b"; // c"#), ["// c"]);
    assert_eq!(lines(r##"b"//" c"/*" br"//" cr#"/*"# // d"##), ["// d"]);
    assert_eq!(
        lines(r###"r#"a "// b"# r"/*" r##"a"#b"## // c"###),
        ["// c"]
    );
    assert_eq!(lines(r#"aé"//" // c"#), ["// c"]);
    assert_eq!(lines("é // c"), ["// c"]);
}

#[test]
fn a_character_opens_no_comment_and_a_lifetime_is_no_character() {
    let source = r#"('/', '"', '\'', '\u{2f}', 'é', '中', '😀', b'/', c'/') // a"#;
    assert_eq!(lines(source), ["// a"]);
    assert_eq!(
        lines("fn f<'a>(x: &'a str) -> &'a str { 'b: loop {} } // c"),
        ["// c"]
    );
    assert_eq!(lines("let r#type = 1; // c"), ["// c"]);
    // A character of two, three and four bytes is read whole: read short,
    // its closing quote would open an escaped character that never closes.
    for source in [r"'é'\' // c", r"'中'\' // c", r"'😀'\' // c"] {
        assert_eq!(lines(source), ["// c"], "{source:?}");
    }
}

#[test]
fn a_raw_string_of_many_hashes_is_read_in_one_pass() {
    // Its `#`s after a `"` alone are counted: counted after each byte, these
    // would take some 10^10 steps.
    let hashes = "#".repeat(200_000);
    let source = format!("r{hashes}\"{hashes}x // c");
    assert_eq!(found(&source), []);
    let closed = format!("r{hashes}\"{hashes}x\"{hashes} // c");
    assert_eq!(lines(&closed), ["// c"]);
}

#[test]
fn what_is_never_closed_runs_to_the_end() {
    for source in [
        "\"abc // d",
        "\"\\",
        "'\\",
        "'\\u{2f // d",
        "r#\"abc // d",
        "x'",
        "r",
        "b",
        // A word with the byte 0x80 in a character of it is read whole, so
        // the `r` it ends with opens no raw string.
        "\u{100}r\"\\\" // c",
        // A number is read whole with the suffix it ends with, so its `r`
        // opens none either.
        "1r\"\\\" // c",
    ] {
        assert_eq!(found(source), [], "{source:?}");
    }
}
