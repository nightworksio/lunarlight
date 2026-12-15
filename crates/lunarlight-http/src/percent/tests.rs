use super::*;

#[test]
fn the_unreserved_characters_are_kept_and_every_other_byte_escaped_in_capitals() {
    assert_eq!(encode(b"aZ09-._~", Kept::UNRESERVED), "aZ09-._~");
    assert_eq!(
        encode("a b/c?d#e%f+g".as_bytes(), Kept::UNRESERVED),
        "a%20b%2Fc%3Fd%23e%25f%2Bg"
    );
    assert_eq!(encode("é".as_bytes(), Kept::UNRESERVED), "%C3%A9");
    assert_eq!(encode(&[0x00, 0x7F, 0xFF], Kept::UNRESERVED), "%00%7F%FF");
    assert_eq!(encode(b"", Kept::UNRESERVED), "");
}

#[test]
fn a_set_keeps_what_it_is_told_to_but_never_a_byte_past_ascii() {
    let path = Kept::UNRESERVED.with(b"/:");
    assert_eq!(encode(b"a/b:c d", path), "a/b:c%20d");
    assert!(path.keeps(b'/'));
    assert!(!Kept::UNRESERVED.keeps(b'/'));
    let odd = Kept::UNRESERVED.with(&[0xC3, 0x80]);
    assert_eq!(odd, Kept::UNRESERVED);
    assert!(!odd.keeps(0xC3));
    assert!(!odd.keeps(0xFF));
    assert!(!Kept::UNRESERVED.keeps(b'%') && !Kept::FORM.keeps(b'%'));
    assert!(Kept::UNRESERVED.keeps(b'z') && Kept::UNRESERVED.keeps(b'0'));
    assert!(!Kept::UNRESERVED.keeps(b' ') && !Kept::UNRESERVED.keeps(0x7F));
}

#[test]
fn a_set_that_keeps_a_percent_keeps_an_escape_and_escapes_a_percent_that_starts_none() {
    let escaped = Kept::UNRESERVED.with(b"%/:?=&");
    assert!(escaped.keeps(b'%'));
    for (text, written) in [
        ("a%20b", "a%20b"),
        ("a%2fb%2F", "a%2fb%2F"),
        ("100%", "100%25"),
        ("100% sure", "100%25%20sure"),
        ("%4", "%254"),
        ("%zz", "%25zz"),
        ("%4g", "%254g"),
        ("%%41", "%25%41"),
        ("%2541", "%2541"),
        (
            "https://x.example/a b?q=%C3%A9&r=é",
            "https://x.example/a%20b?q=%C3%A9&r=%C3%A9",
        ),
        ("%", "%25"),
        ("", ""),
    ] {
        assert_eq!(encode(text.as_bytes(), escaped), written, "{text}");
    }
    assert_eq!(encode(b"100%", Kept::UNRESERVED), "100%25");
    assert_eq!(encode(b"%41", Kept::UNRESERVED), "%2541");
}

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
fn the_lenient_decoder_reads_an_escape_in_either_case_and_anything_else_as_itself() {
    assert_eq!(decode("a%2Fb%2fc"), b"a/b/c");
    assert_eq!(decode("%C3%A9"), "é".as_bytes());
    assert_eq!(decode("%FF"), [0xFF]);
    assert_eq!(decode("100%"), b"100%");
    assert_eq!(decode("%4"), b"%4");
    assert_eq!(decode("%zz%4g"), b"%zz%4g");
    assert_eq!(decode("%%41"), b"%A");
    assert_eq!(decode("a+b"), b"a+b");
    assert_eq!(decode("%2541"), b"%41");
    assert_eq!(decode(""), b"");
    assert_eq!(decode(b"%41\xFF%"), b"A\xFF%");
}

#[test]
fn a_form_keeps_a_star_and_escapes_a_tilde() {
    assert_eq!(encode(b"aZ09*-._~ /", Kept::FORM), "aZ09*-._%7E%20%2F");
    assert!(Kept::FORM.keeps(b'*') && !Kept::UNRESERVED.keeps(b'*'));
    assert!(!Kept::FORM.keeps(b'~') && !Kept::FORM.keeps(b'+'));
}

#[test]
fn a_form_writes_a_space_as_a_plus_and_a_plus_escaped() {
    assert_eq!(form(b"a b+c*~"), "a+b%2Bc*%7E");
    assert_eq!(form(b"  "), "++");
    assert_eq!(form("é".as_bytes()), "%C3%A9");
    assert_eq!(form(b""), "");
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
