use lunarlight_testkit::fits;

use super::*;

#[test]
fn a_byte_that_is_no_text_is_written_as_its_escape() {
    let cases: &[(&[u8], &str)] = &[
        (b"", ""),
        (b"caf\xe9", r"caf\xe9"),
        (b"\x00\xff\x80 \n", r"\u{0}\xff\x80 \n"),
        // A character cut short is each of its bytes, and what follows is
        // read on from.
        (b"\xf0\x9f\x98 a\xe2\x82", r"\xf0\x9f\x98 a\xe2\x82"),
        // A sequence longer than it need be, and a half of a pair.
        (b"\xc0\xaf\xed\xa0\x80", r"\xc0\xaf\xed\xa0\x80"),
        ("caf\u{e9} \u{202e}".as_bytes(), "caf\u{e9} \\u{202e}"),
    ];
    for (bytes, shown) in cases {
        assert_eq!(ShownBytes(bytes).to_string(), *shown);
        assert_eq!(shown_within(*bytes, shown.len()), *shown);
    }
    assert_eq!(
        format!("{:?}", ShownBytes(b"a\xff")),
        r#"ShownBytes("a\xff")"#
    );
    assert_eq!(
        format!("{:?}", ShownBytes(b"a\"b")),
        r#"ShownBytes("a\"b")"#
    );
}

#[test]
fn a_writer_that_fails_stops_the_bytes_too() {
    let shown = ShownBytes(b"a\xffb\n");
    let whole = shown.to_string().len();
    for room in 0..whole {
        assert!(!fits(&shown, room), "{room}");
    }
    assert!(fits(&shown, whole));
}

#[test]
fn a_value_is_cut_to_its_columns_with_an_ellipsis() {
    for (value, most, shown) in [
        ("", 0, ""),
        ("abc", 3, "abc"),
        ("abc", 4, "abc"),
        ("abc", 2, "a\u{2026}"),
        ("abc", 1, "\u{2026}"),
        ("abc", 0, ""),
        // White space before the cut is left out.
        ("ab  cd", 5, "ab\u{2026}"),
        ("   cd", 3, "\u{2026}"),
        // Two columns each, of which half a one is never written.
        ("\u{540d}\u{524d}\u{540d}", 6, "\u{540d}\u{524d}\u{540d}"),
        ("\u{540d}\u{524d}\u{540d}", 5, "\u{540d}\u{524d}\u{2026}"),
        ("\u{540d}\u{524d}\u{540d}", 4, "\u{540d}\u{2026}"),
        // An accent stays with its letter, at the edge too.
        ("abe\u{301}", 3, "abe\u{301}"),
        ("ae\u{301}bc", 3, "ae\u{301}\u{2026}"),
        // An escape is kept whole or left out whole.
        ("a\u{1b}b", 8, r"a\u{1b}b"),
        ("a\u{1b}bc", 8, "a\\u{1b}\u{2026}"),
        ("a\u{1b}b", 7, "a\u{2026}"),
        ("\u{301}", 0, "\u{301}"),
    ] {
        assert_eq!(shown_within(value, most), shown, "{value:?} {most}");
    }
    assert_eq!(shown_within(b"a\xff\xff", 8), "a\\xff\u{2026}");
}

#[test]
fn a_line_is_broken_at_the_last_space_that_leaves_it_within_the_width() {
    let cases: &[(&str, usize, &[&str])] = &[
        ("", 5, &[""]),
        ("one two", 7, &["one two"]),
        ("one two", 6, &["one", "two"]),
        // The space at the edge is left out with those after it.
        ("one two", 3, &["one", "two"]),
        ("one    two", 4, &["one", "two"]),
        ("one two  three", 7, &["one two", "three"]),
        // The last word that fits stays, and the one that does not goes on.
        ("a bc de fgh", 6, &["a bc", "de fgh"]),
        // What a line starts and ends with is kept.
        ("  one two ", 6, &["  one", "two "]),
        ("one ", 4, &["one "]),
        ("one ", 3, &["one"]),
        ("      ", 4, &[""]),
        ("      ab", 4, &["ab"]),
        ("  abcd", 4, &["  ab", "cd"]),
    ];
    for (text, width, lines) in cases {
        assert_eq!(wrapped(*text, *width), *lines, "{text:?} {width}");
    }
}

#[test]
fn a_word_wider_than_a_line_is_broken_between_its_pieces() {
    let cases: &[(&str, usize, &[&str])] = &[
        ("abcdefg", 3, &["abc", "def", "g"]),
        ("a bcdefg", 4, &["a", "bcde", "fg"]),
        (
            "\u{540d}\u{524d}\u{540d}",
            5,
            &["\u{540d}\u{524d}", "\u{540d}"],
        ),
        ("abe\u{301}f", 3, &["abe\u{301}", "f"]),
        ("ab\u{1b}c", 7, &["ab", "\\u{1b}c"]),
        // A piece that does not fit beside its word on a line goes alone.
        ("x ab\u{1b}", 6, &["x ab", "\\u{1b}"]),
        ("x ab\u{1b}", 7, &["x ab", "\\u{1b}"]),
        ("x ab\u{1b}", 8, &["x", "ab\\u{1b}"]),
        // One piece wider than a line, between its characters.
        ("\u{e0041}", 4, &["\\u{e", "0041", "}"]),
        ("a\u{903}\u{903}\u{903}", 3, &["a\u{903}\u{903}", "\u{903}"]),
        ("a\u{903}\u{903}\u{903}", 4, &["a\u{903}\u{903}\u{903}"]),
    ];
    for (text, width, lines) in cases {
        assert_eq!(wrapped(*text, *width), *lines, "{text:?} {width}");
    }
}

#[test]
fn a_width_no_character_fits_is_the_fewest_columns() {
    for width in 0..=2 {
        assert_eq!(wrapped("a\u{540d}bc", width), ["a", "\u{540d}", "bc"]);
    }
    assert_eq!(wrapped("a\u{540d}bc", 3), ["a\u{540d}", "bc"]);
}

#[test]
fn the_text_s_own_lines_end_as_they_are_shown_to() {
    for text in [
        "",
        "\n",
        "a\r\nb\n",
        "a\rb\r",
        "\r\r\n",
        "a\n\n  b \u{1b}[2J\u{202e}",
    ] {
        assert_eq!(
            wrapped(text, usize::MAX).join("\n"),
            crate::ShownLines(text).to_string(),
            "{text:?}"
        );
    }
    assert_eq!(wrapped(b"a\xff\nb", 9), [r"a\xff", "b"]);
}

#[test]
fn nothing_a_line_holds_acts_on_the_terminal_and_none_is_too_wide() {
    let text =
        "red\u{1b}[31m \u{9b}2J \u{202e}drow \u{540d}\u{524d}\t\u{7} e\u{301}\u{301} \u{200d}x";
    // The `\\` an escape is written with stands for itself.
    let acts = |character: char| character != '\\' && escaped(character);
    for width in 2..40 {
        for line in wrapped(text, width) {
            assert!(!line.contains(acts), "{line:?}");
            assert!(columns(&line) <= width, "{line:?} {width}");
        }
        let cut = shown_within(text, width);
        assert!(!cut.contains(acts), "{cut:?}");
        assert!(columns(&cut) <= width, "{cut:?} {width}");
    }
}

#[test]
fn a_text_that_is_long_in_any_way_is_wrapped_in_one_pass() {
    // One cluster of many characters, and many spaces: each is read once.
    let marks = "a".to_owned() + &"\u{903}".repeat(20_000);
    assert_eq!(wrapped(&marks, 2).len(), 10_001);
    let spaces = " ".repeat(20_000) + "a";
    assert_eq!(wrapped(&spaces, 2), ["a"]);
}

#[test]
fn a_value_cut_in_the_middle_keeps_its_start_and_its_end() {
    let cut = |value: &str, most| Cut::new(most).middle().shown(value);
    for (value, most, shown) in [
        ("", 0, ""),
        ("abcdefg", 7, "abcdefg"),
        // The odd column is the start's.
        ("abcdefg", 6, "abc\u{2026}fg"),
        ("abcdefg", 5, "ab\u{2026}fg"),
        ("abcdefg", 2, "a\u{2026}"),
        ("abcdefg", 1, "\u{2026}"),
        ("abcdefg", 0, ""),
        // White space on either side of the cut is left out.
        ("ab  cd  ef", 9, "ab\u{2026}ef"),
        // A wide character that does not fit its half is left out of it.
        (
            "\u{540d}\u{524d}\u{540d}\u{524d}",
            7,
            "\u{540d}\u{2026}\u{524d}",
        ),
        // An accent stays with its letter, and an escape is whole.
        ("abcdefe\u{301}", 5, "ab\u{2026}fe\u{301}"),
        ("\u{1b}abcdefgh", 9, "\u{2026}efgh"),
        ("abcdefgh\u{1b}", 9, "abcd\u{2026}"),
    ] {
        assert_eq!(cut(value, most), shown, "{value:?} {most}");
    }
    assert_eq!(
        Cut::new(6).middle().shown(b"a\xffbcd"),
        "a\u{2026}cd",
        "the escape of a byte is four columns"
    );
}

#[test]
fn a_cut_is_marked_as_the_caller_says() {
    let cut = |most| Cut::new(most).mark("...");
    assert_eq!(cut(7).shown("abcdefg"), "abcdefg");
    assert_eq!(cut(6).shown("abcdefg"), "abc...");
    assert_eq!(cut(6).middle().shown("abcdefg"), "ab...g");
    // As much of the mark as the columns hold.
    assert_eq!(cut(3).shown("abcdefg"), "...");
    assert_eq!(cut(2).shown("abcdefg"), "..");
    assert_eq!(cut(0).shown("abcdefg"), "");
    assert_eq!(cut(2).shown("ab"), "ab");
    let shown = Cut::new(9).mark("\u{1b}").shown("abcdefghij");
    assert_eq!(shown, r"abc\u{1b}", "a mark acts on no terminal either");
    assert_eq!(Cut::new(3).mark("").shown("abcdefg"), "abc");
}

#[test]
fn a_word_wider_than_a_line_is_left_whole_where_that_is_asked() {
    for (text, width, lines) in [
        ("", 8, vec![""]),
        ("one two three", 8, vec!["one two", "three"]),
        ("see a/long/path now", 6, vec!["see", "a/long/path", "now"]),
        ("a/long/path", 6, vec!["a/long/path"]),
        ("a/long/path  now", 6, vec!["a/long/path", "now"]),
        ("  a/long/path now", 6, vec!["  a/long/path", "now"]),
        ("a b/long/path\nc", 6, vec!["a", "b/long/path", "c"]),
        ("abcdef gh", 6, vec!["abcdef", "gh"]),
        ("\u{1b}b c", 4, vec![r"\u{1b}b", "c"]),
        ("\u{540d}\u{524d} a", 0, vec!["\u{540d}\u{524d}", "a"]),
    ] {
        assert_eq!(wrapped_whole(text, width), lines, "{text:?} {width}");
    }
}
