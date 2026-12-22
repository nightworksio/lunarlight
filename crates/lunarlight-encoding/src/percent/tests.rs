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
fn what_a_set_that_keeps_a_percent_writes_is_written_again_as_it_is_in_whole_escapes() {
    let escaped = Kept::UNRESERVED.with(b"%");
    for text in ["a%20b", "100%", "%%41", "%zz%4", "é%C3%A9", "%25"] {
        let once = encode(text.as_bytes(), escaped);
        assert_eq!(encode(once.as_bytes(), escaped), once, "{text}");
        // Every `%` it wrote starts an escape.
        let mut rest = once.as_bytes();
        while let Some((&byte, after)) = rest.split_first() {
            rest = if let Some((_, more)) = unescape(rest) {
                more
            } else {
                assert_ne!(byte, b'%', "{text}");
                after
            };
        }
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
fn an_escape_is_written_in_capitals_after_what_a_text_holds() {
    let mut written = String::from("a");
    for byte in [0x00, 0x0a, 0x2f, 0xab, 0xff] {
        write_escape(&mut written, byte);
    }
    assert_eq!(written, "a%00%0A%2F%AB%FF");
}

#[test]
fn an_escape_is_read_where_a_percent_and_two_digits_start_the_bytes() {
    assert_eq!(unescape(b"%41"), Some((b'A', &b""[..])));
    assert_eq!(unescape(b"%c3%A9"), Some((0xc3, &b"%A9"[..])));
    assert_eq!(unescape(b"%ffrest"), Some((0xff, &b"rest"[..])));
    for bytes in [
        &b""[..],
        b"%",
        b"%4",
        b"%4g",
        b"%g4",
        b"a%41",
        b"41",
        b"%\xc3\xa9",
    ] {
        assert_eq!(unescape(bytes), None, "{bytes:?}");
    }
}

#[test]
fn every_byte_escaped_is_read_back_as_itself() {
    for byte in 0..=u8::MAX {
        let mut written = String::new();
        write_escape(&mut written, byte);
        assert_eq!(unescape(written.as_bytes()), Some((byte, &b""[..])));
        assert_eq!(decode(&written), [byte]);
        assert_eq!(
            unescape(written.to_ascii_lowercase().as_bytes()),
            Some((byte, &b""[..]))
        );
    }
}

#[test]
fn the_unreserved_set_keeps_its_sixty_six_characters_and_no_other_byte() {
    for byte in 0..=u8::MAX {
        let unreserved = byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
        assert_eq!(Kept::UNRESERVED.keeps(byte), unreserved, "{byte:#04x}");
    }
    // The neighbours of each run of letters and digits, and of each sign.
    for byte in b"/:@[`{,+*\x7f\x80\xff\x00 " {
        assert!(!Kept::UNRESERVED.keeps(*byte), "{byte:#04x}");
    }
    for byte in b"09AZaz-._~" {
        assert!(Kept::UNRESERVED.keeps(*byte), "{byte:#04x}");
    }
}

#[test]
fn the_form_set_keeps_its_sixty_six_characters_and_no_other_byte() {
    for byte in 0..=u8::MAX {
        let form = byte.is_ascii_alphanumeric() || b"*-._".contains(&byte);
        assert_eq!(Kept::FORM.keeps(byte), form, "{byte:#04x}");
    }
    for byte in b"/:@[`{,+)~\x7f\x80\xff\x00 " {
        assert!(!Kept::FORM.keeps(*byte), "{byte:#04x}");
    }
    for byte in b"09AZaz*-._" {
        assert!(Kept::FORM.keeps(*byte), "{byte:#04x}");
    }
}

#[test]
fn a_byte_kept_twice_is_kept() {
    let twice = Kept::UNRESERVED.with(b"a/").with(b"/a").with(b"//");
    assert!(twice.keeps(b'a') && twice.keeps(b'/'));
    assert_eq!(twice, Kept::UNRESERVED.with(b"/"));
    assert_eq!(encode(b"a/b c", twice), "a/b%20c");
}

#[test]
fn the_first_and_the_last_ascii_byte_can_be_kept_and_the_next_cannot() {
    let ends = Kept::UNRESERVED.with(&[0x00, 0x7f, 0x80]);
    assert!(ends.keeps(0x00) && ends.keeps(0x7f));
    assert!(!ends.keeps(0x80) && !ends.keeps(0x01) && !ends.keeps(0x1f));
    assert_eq!(encode(&[0x00, 0x7f, 0x80], ends), "\0\u{7f}%80");
}

#[test]
fn an_escape_keeps_its_place_between_bytes_that_are_escaped_or_kept() {
    // The byte after a kept escape is read on its own, and so is the one
    // after a `%` that starts none.
    let escaped = Kept::UNRESERVED.with(b"%");
    assert_eq!(encode(b"%41%4", escaped), "%41%254");
    assert_eq!(encode(b"%4%41", escaped), "%254%41");
    assert_eq!(encode(b"%g1 %1g", escaped), "%25g1%20%251g");
    assert_eq!(decode("%4%41%"), b"%4A%");
    assert_eq!(decode("%%%41"), b"%%A");
}
