use lunarlight_encoding::percent::{Kept, encode};

use super::*;

#[test]
fn what_a_set_that_keeps_a_percent_writes_is_written_again_as_it_is_and_decodes_strictly() {
    let escaped = Kept::UNRESERVED.with(b"%");
    for text in ["a%20b", "100%", "%%41", "%zz%4", "é%C3%A9", "%25"] {
        let once = encode(text.as_bytes(), escaped);
        assert_eq!(encode(once.as_bytes(), escaped), once, "{text}");
        assert!(decode_text(&once).is_ok(), "{text}");
    }
}

#[test]
fn the_strict_decoder_reads_what_the_lenient_one_does_where_it_is_whole_text() {
    assert_eq!(decode_text("a%2Fb%2fc").unwrap(), "a/b/c");
    assert_eq!(decode_text("caf%C3%A9").unwrap(), "café");
    assert_eq!(decode_text("café").unwrap(), "café");
    assert_eq!(decode_text("a+b").unwrap(), "a+b");
    assert_eq!(decode_text("").unwrap(), "");
}

#[test]
fn the_strict_decoder_refuses_a_percent_that_starts_no_escape_where_it_stands() {
    for (text, at) in [
        ("100%", 3),
        ("a%4", 1),
        ("ab%zz", 2),
        ("%4g", 0),
        ("%41%", 3),
    ] {
        let refused = decode_text(text).unwrap_err();
        assert_eq!(refused.reason(), PercentKind::Escape, "{text}");
        assert_eq!(refused.kind(), "escape");
        assert_eq!(refused.at(), at, "{text}");
    }
}

#[test]
fn the_strict_decoder_refuses_bytes_that_are_no_utf8_at_where_they_are_written() {
    for (text, at) in [("%FF", 0), ("ab%C3", 2), ("a%C3%28", 1), ("%41%E2%82", 3)] {
        let refused = decode_text(text).unwrap_err();
        assert_eq!(refused.reason(), PercentKind::Text, "{text}");
        assert_eq!(refused.kind(), "text");
        assert_eq!(refused.at(), at, "{text}");
    }
}

#[test]
fn an_error_says_where_and_never_what() {
    let refused = decode_text("token=s3cr3t%").unwrap_err();
    let shown = refused.to_string();
    assert_eq!(
        shown,
        "a `%` is not followed by two hexadecimal digits, at byte 12"
    );
    assert!(!format!("{refused:?}").contains("s3cr3t"));
    let refused = decode_text("%FF").unwrap_err();
    assert_eq!(
        refused.to_string(),
        "what the text decodes to is not UTF-8, at byte 0"
    );
}
