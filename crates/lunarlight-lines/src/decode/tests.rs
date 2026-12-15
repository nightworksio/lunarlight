use super::*;

/// A document of two units in UTF-16 with its low byte first, after its
/// mark, as a translation tool exports one.
const EXPORTED: &str = "<tmx>\r\n<tu>één</tu>\r\n<tu>👩</tu>\r\n</tmx>";

/// `text` as UTF-16 in the byte order of `encoding`, with no mark.
fn utf16(text: &str, encoding: Encoding) -> Vec<u8> {
    text.encode_utf16()
        .flat_map(|unit| match encoding {
            Encoding::Utf16Be => unit.to_be_bytes(),
            _ => unit.to_le_bytes(),
        })
        .collect()
}

fn decoded(decoding: Decoding, bytes: &[u8]) -> (String, Encoding, bool) {
    let decoded = decoding.decode(bytes).unwrap();
    (
        decoded.text().to_owned(),
        decoded.encoding(),
        decoded.marked(),
    )
}

fn refused(decoding: Decoding, bytes: &[u8]) -> (&'static str, Option<usize>, Option<usize>) {
    let error = decoding.decode(bytes).unwrap_err();
    (error.kind(), error.at(), error.line())
}

#[test]
fn utf8_is_read_as_utf8_without_its_byte_order_mark() {
    let plain = Decoding::new(64);
    assert_eq!(
        decoded(plain, "Café Plein".as_bytes()),
        ("Café Plein".to_owned(), Encoding::Utf8, false)
    );
    assert_eq!(
        decoded(plain, b"\xEF\xBB\xBFDatum"),
        ("Datum".to_owned(), Encoding::Utf8, true)
    );
    // One mark is the file's; a second is a character of its text.
    assert_eq!(decoded(plain, b"\xEF\xBB\xBF\xEF\xBB\xBFa").0, "\u{FEFF}a");
    assert_eq!(decoded(plain, b""), (String::new(), Encoding::Utf8, false));
    let borrowed = plain.decode(b"abc").unwrap().into_text();
    assert!(matches!(borrowed, Cow::Borrowed("abc")));
}

#[test]
fn bytes_that_are_not_utf8_are_refused_where_they_stop_being_it() {
    let plain = Decoding::new(64);
    assert_eq!(refused(plain, b"\xC3\x28"), ("not_utf8", Some(0), Some(1)));
    assert_eq!(refused(plain, b"a\nb\xFF"), ("not_utf8", Some(3), Some(2)));
    // A character cut short at the end, and one in more bytes than it takes.
    assert_eq!(
        refused(plain, b"ab\xE2\x82"),
        ("not_utf8", Some(2), Some(1))
    );
    assert_eq!(refused(plain, b"\xC0\xAF"), ("not_utf8", Some(0), Some(1)));
    // The mark is counted in the byte, and is not on a line of its own.
    assert_eq!(
        refused(plain, b"\xEF\xBB\xBF\r\n\xFF"),
        ("not_utf8", Some(5), Some(2))
    );
    // The line is counted by the decoding's line ends.
    assert_eq!(refused(plain, b"a\rb\xFF"), ("not_utf8", Some(3), Some(2)));
    let newline = plain.ends(Ends::Newline);
    assert_eq!(
        refused(newline, b"a\rb\xFF"),
        ("not_utf8", Some(3), Some(1))
    );
    // Without UTF-16 asked for, its mark is two bytes that are not UTF-8.
    assert_eq!(
        refused(plain, b"\xFF\xFEa\x00"),
        ("not_utf8", Some(0), Some(1))
    );
}

#[test]
fn a_file_that_is_not_utf8_is_read_as_windows_1252() {
    let exports = Decoding::new(64).windows_1252();
    assert_eq!(
        decoded(exports, b"Caf\xE9 Plein"),
        ("Café Plein".to_owned(), Encoding::Windows1252, false)
    );
    assert_eq!(
        decoded(exports, b"\x80 5,00 \x96 \x93ok\x94 \xFF").0,
        "€ 5,00 – “ok” ÿ"
    );
    assert_eq!(
        decoded(exports, b"\x81\x9F\x7F\xA0").0,
        "\u{0081}Ÿ\u{007F}\u{00A0}"
    );
    // UTF-8 stays UTF-8, its mark left out.
    assert_eq!(
        decoded(exports, b"\xEF\xBB\xBFcaf\xC3\xA9"),
        ("café".to_owned(), Encoding::Utf8, true)
    );
    // Bytes that are not UTF-8 were not written as UTF-8, whatever they
    // open with, and a mark of UTF-16 is not read unless asked for.
    assert_eq!(
        decoded(exports, b"\xEF\xBB\xBF\xE9"),
        ("ï»¿é".to_owned(), Encoding::Windows1252, false)
    );
    assert_eq!(decoded(exports, b"\xFF\xFEa\x00").0, "ÿþa\u{0}");
}

#[test]
fn every_byte_is_a_character_of_windows_1252_as_whatwg_reads_it() {
    // WHATWG's index of windows-1252, from 0x80 to 0x9F.
    let table = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8D}Ž\u{8F}\u{90}‘’“”•–—˜™š›œ\u{9D}žŸ";
    let high: Vec<char> = (0x80..=0x9F).map(windows_1252).collect();
    assert_eq!(high, table.chars().collect::<Vec<_>>());
    for undefined in [0x81, 0x8D, 0x8F, 0x90, 0x9D] {
        assert_eq!(u32::from(windows_1252(undefined)), u32::from(undefined));
    }
    for byte in (0..0x80).chain(0xA0..=0xFF) {
        assert_eq!(windows_1252(byte), char::from(byte), "{byte:#x}");
    }
    let every: Vec<u8> = (0..=255).collect();
    let text = Decoding::new(256).windows_1252().decode(&every).unwrap();
    assert_eq!(text.text().chars().count(), 256);
}

#[test]
fn utf16_is_read_in_the_byte_order_its_mark_says() {
    let marked = Decoding::new(1024).utf16();
    for (encoding, mark) in [
        (Encoding::Utf16Le, &b"\xFF\xFE"[..]),
        (Encoding::Utf16Be, &b"\xFE\xFF"[..]),
    ] {
        let bytes = [mark, &utf16(EXPORTED, encoding)].concat();
        assert_eq!(
            decoded(marked, &bytes),
            (EXPORTED.to_owned(), encoding, true)
        );
        // Without a mark, and with no first character named, it is no
        // UTF-16: ASCII and zeros are UTF-8, NUL included, and the rest is
        // refused.
        let ascii = utf16("<a/>", encoding);
        assert_eq!(decoded(marked, &ascii).1, Encoding::Utf8);
        let unmarked = utf16(EXPORTED, encoding);
        assert_eq!(refused(marked, &unmarked).0, "not_utf8");
    }
    assert_eq!(
        decoded(marked, b"\xFF\xFE"),
        (String::new(), Encoding::Utf16Le, true)
    );
    // A mark of UTF-8 is still UTF-8.
    assert_eq!(decoded(marked, b"\xEF\xBB\xBFa").1, Encoding::Utf8);
}

#[test]
fn utf16_without_a_mark_is_told_by_the_first_character_of_its_format() {
    let xml = Decoding::new(1024).starting_with(b'<');
    for encoding in [Encoding::Utf16Le, Encoding::Utf16Be] {
        let bytes = utf16(EXPORTED, encoding);
        assert_eq!(decoded(xml, &bytes), (EXPORTED.to_owned(), encoding, false));
    }
    // It reads a mark as well.
    assert_eq!(decoded(xml, b"\xFE\xFF\x00a").0, "a");
    // A text that starts otherwise is UTF-8.
    assert_eq!(
        decoded(xml, b"<a/>"),
        ("<a/>".to_owned(), Encoding::Utf8, false)
    );
    for encoding in [Encoding::Utf16Le, Encoding::Utf16Be] {
        assert_eq!(decoded(xml, &utf16(" <a/>", encoding)).1, Encoding::Utf8);
    }
    // NUL is one byte and a zero in no UTF-16 that says anything, so it
    // is not looked for: NULs are UTF-8.
    let nul = Decoding::new(64).starting_with(0);
    assert_eq!(decoded(nul, b"\x00\x00a\x00").1, Encoding::Utf8);
    assert_eq!(decoded(nul, b"\xFF\xFEa\x00").1, Encoding::Utf16Le);
}

#[test]
fn a_byte_that_is_not_ascii_is_no_first_character() {
    let told = Decoding::new(64).starting_with(0xE9);
    assert_eq!(
        refused(told, b"\xE9\x00a\x00"),
        ("not_utf8", Some(0), Some(1))
    );
    assert_eq!(decoded(told, b"\xFF\xFEa\x00").0, "a");
}

#[test]
fn a_surrogate_pair_is_one_character_and_half_of_one_is_refused() {
    let marked = Decoding::new(64).utf16();
    assert_eq!(decoded(marked, b"\xFF\xFE\x3D\xD8\x69\xDC").0, "👩");
    assert_eq!(decoded(marked, b"\xFE\xFF\xD8\x3D\xDC\x69").0, "👩");
    // A high half followed by a character, a low half alone, a high half
    // at the end, and two high halves.
    assert_eq!(
        refused(marked, b"\xFF\xFEA\x00\n\x00\x3D\xD8A\x00"),
        ("lone_surrogate", Some(6), Some(2))
    );
    assert_eq!(
        refused(marked, b"\xFF\xFE\x69\xDC"),
        ("lone_surrogate", Some(2), Some(1))
    );
    assert_eq!(
        refused(marked, b"\xFF\xFE\x00\xD8"),
        ("lone_surrogate", Some(2), Some(1))
    );
    assert_eq!(
        refused(marked, b"\xFF\xFE\x3D\xD8\x3D\xD8\x69\xDC"),
        ("lone_surrogate", Some(2), Some(1))
    );
    // After a pair, the byte counts the pair's four.
    assert_eq!(
        refused(marked, b"\xFF\xFE\x3D\xD8\x69\xDC\x69\xDC"),
        ("lone_surrogate", Some(6), Some(1))
    );
}

#[test]
fn utf16_cut_short_by_a_byte_is_refused_at_that_byte() {
    let marked = Decoding::new(64).utf16();
    assert_eq!(
        refused(marked, b"\xFF\xFE<\x00?"),
        ("odd_length", Some(4), Some(1))
    );
    assert_eq!(
        refused(marked, b"\xFE\xFF\x00a\x00\r\x00\nb"),
        ("odd_length", Some(8), Some(2))
    );
    // The first fault is named: a lone half before the odd byte.
    assert_eq!(
        refused(marked, b"\xFF\xFE\x00\xD8a"),
        ("lone_surrogate", Some(2), Some(1))
    );
    let xml = Decoding::new(64).starting_with(b'<');
    assert_eq!(refused(xml, b"<\x00a"), ("odd_length", Some(2), Some(1)));
}

#[test]
fn the_bound_counts_the_bytes_before_they_are_decoded() {
    // One character from four bytes is refused under a bound of three.
    let utf16 = Decoding::new(3).utf16();
    assert_eq!(refused(utf16, b"\xFF\xFEa\x00"), ("too_large", None, None));
    assert_eq!(
        utf16.decode(b"\xFF\xFEa\x00").unwrap_err().reason(),
        DecodeKind::TooLarge { most: 3 }
    );
    // Two bytes that decode into six are read under a bound of two.
    let exports = Decoding::new(2).windows_1252();
    assert_eq!(decoded(exports, b"\x80\x80").0, "€€");
    assert_eq!(refused(exports, b"\x80\x80\x80"), ("too_large", None, None));
    // The bound refuses before anything is read, so a fault past it is not
    // what is named.
    assert_eq!(
        refused(Decoding::new(1), b"\xFF\xFF"),
        ("too_large", None, None)
    );
    assert_eq!(Decoding::new(7).most(), 7);
    assert_eq!(decoded(Decoding::new(0), b"").0, "");
}

#[test]
fn each_part_of_the_text_knows_the_bytes_it_was_read_from() {
    // UTF-8 after a mark: one byte for one.
    let utf8 = Decoding::new(64)
        .decode(b"\xEF\xBB\xBFa\xC3\xA9\n")
        .unwrap();
    assert_eq!(utf8.source_len(0..utf8.text().len()), 4);
    assert_eq!(utf8.source_offset(0), 3);
    assert_eq!(utf8.source_offset(3), 6);
    // UTF-16: two bytes for a code unit, four for a pair.
    let bytes = [&b"\xFF\xFE"[..], &utf16("aé\n👩", Encoding::Utf16Le)].concat();
    let wide = Decoding::new(64).utf16().decode(&bytes).unwrap();
    assert_eq!(wide.text(), "aé\n👩");
    assert_eq!(wide.source_len(0..1), 2);
    assert_eq!(wide.source_len(1..3), 2);
    assert_eq!(wide.source_len(4..8), 4);
    assert_eq!(wide.source_offset(wide.text().len()), bytes.len());
    // A character counts where it begins: inside `é` is where its bytes
    // end, and a range that starts inside it leaves it out.
    assert_eq!(wide.source_offset(2), 6);
    assert_eq!(wide.source_len(2..4), 2);
    // Past the end is the end, and a range turned around is empty.
    assert_eq!(wide.source_offset(99), bytes.len());
    assert_eq!(wide.source_len(4..99), 4);
    assert_eq!(wide.source_len(5..99), 0);
    assert_eq!(wide.source_len(Range { start: 3, end: 1 }), 0);
    // Windows-1252: a byte for a character, however long it is in UTF-8.
    let exports = Decoding::new(64).windows_1252();
    let old = exports.decode(b"\x80\xE9a").unwrap();
    assert_eq!(old.text(), "€éa");
    assert_eq!(old.source_len(0..3), 1);
    assert_eq!(old.source_offset(old.text().len()), 3);
}

#[test]
fn each_line_is_held_to_the_bytes_that_were_sent() {
    let bytes = [&b"\xFE\xFF"[..], &utf16("ab\r\ncd\n", Encoding::Utf16Be)].concat();
    let decoded = Decoding::new(64).utf16().decode(&bytes).unwrap();
    let sent: Vec<(usize, usize)> = crate::split(decoded.text(), Ends::All)
        .map(|line| {
            let start = decoded.source_offset(line.whole.start);
            (start, start + decoded.source_len(line.whole))
        })
        .collect();
    assert_eq!(sent, [(2, 10), (10, 16), (16, 16)]);
}

#[test]
fn an_encoding_is_named_as_whatwg_names_it() {
    for (encoding, name) in [
        (Encoding::Utf8, "utf-8"),
        (Encoding::Utf16Le, "utf-16le"),
        (Encoding::Utf16Be, "utf-16be"),
        (Encoding::Windows1252, "windows-1252"),
    ] {
        assert_eq!(encoding.name(), name);
        assert_eq!(encoding.to_string(), name);
    }
}

#[test]
fn nothing_shows_the_text() {
    let decoded = Decoding::new(64).decode(b"\xEF\xBB\xBFsecret").unwrap();
    assert_eq!(
        format!("{decoded:?}"),
        "Decoded { bytes: 6, encoding: Utf8, marked: true, .. }"
    );
    assert_eq!(
        format!("{:?}", Decoding::new(5).windows_1252()),
        "Decoding { most: 5, ends: All, utf16: false, first: None, windows_1252: true }"
    );
    let copy = decoded.clone();
    assert_eq!(copy, decoded);
}

#[test]
fn each_refusal_says_why_and_where_without_the_bytes() {
    let cases = [
        (
            Decoding::new(1).decode(b"ab"),
            "too_large",
            "there is more than 1 byte, which is more than is read",
            "DecodeError { kind: TooLarge { most: 1 }, at: None, line: None }",
        ),
        (
            Decoding::new(2).decode(b"abc"),
            "too_large",
            "there are more than 2 bytes, which is more than is read",
            "DecodeError { kind: TooLarge { most: 2 }, at: None, line: None }",
        ),
        (
            Decoding::new(64).decode(b"a\n\xFF"),
            "not_utf8",
            "line 2: byte 2 is not UTF-8",
            "DecodeError { kind: NotUtf8, at: Some(2), line: Some(2) }",
        ),
        (
            Decoding::new(64).utf16().decode(b"\xFF\xFE\x00\xD8"),
            "lone_surrogate",
            "line 1: the UTF-16 code unit at byte 2 is half of a surrogate pair without its other half",
            "DecodeError { kind: LoneSurrogate, at: Some(2), line: Some(1) }",
        ),
        (
            Decoding::new(64).utf16().decode(b"\xFF\xFEa"),
            "odd_length",
            "line 1: byte 2 is the last, and half of a UTF-16 code unit",
            "DecodeError { kind: OddLength, at: Some(2), line: Some(1) }",
        ),
    ];
    for (answer, kind, message, debug) in cases {
        let error = answer.unwrap_err();
        assert_eq!(error.kind(), kind);
        assert_eq!(error.reason().name(), kind);
        assert_eq!(error.to_string(), message);
        assert_eq!(format!("{error:?}"), debug);
        let boxed: Box<dyn std::error::Error> = Box::new(error);
        assert_eq!(boxed.to_string(), message);
    }
    let placed = Decoding::new(64).decode(b"\n\xFF").unwrap_err();
    assert_eq!(
        placed.place().map(|place| (place.offset(), place.line())),
        Some((1, 2))
    );
}
