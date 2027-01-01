use super::*;

#[test]
fn a_quote_closes_at_its_own_level_or_the_one_around_it() {
    for (escapes, level, closing) in [
        (0, 0, true),
        (1, 0, false),
        (2, 0, true),
        (3, 0, false),
        (0, 1, true),
        (1, 1, true),
        (2, 1, false),
        (3, 1, false),
        (5, 1, true),
        (1, 3, true),
        (3, 3, true),
        (4, 3, false),
        (7, 3, false),
        (11, 3, true),
    ] {
        assert_eq!(closes(escapes, level), closing, "{escapes} at {level}");
    }
}

#[test]
fn a_value_ends_where_its_quote_or_the_string_around_it_does() {
    for (text, value) in [
        (r#""a\"b" c"#, Some(r#"a\"b"#)),
        (r#"\"a\\\"b\" c"#, Some(r#"a\\\"b"#)),
        // Three backslashes for the value, one for the string it is written in.
        (r#"\\\"ab\"x"#, Some("ab")),
        (r#""ab"#, Some("ab")),
        (r#""""#, None),
        ("ab", None),
    ] {
        let found = quoted(text.as_bytes(), Around::default()).map(|range| &text[range]);
        assert_eq!(found, value, "{text}");
    }
}

#[test]
fn a_string_is_closed_as_it_was_opened() {
    let code = Around {
        backtick: true,
        ..Around::default()
    };
    let open = Around {
        apostrophe: true,
        ..Around::default()
    };
    for (text, around, value) in [
        (r#""""a"b""c"""d"#, Around::default(), Some(r#"a"b""c"#)),
        ("'''a'b'''", Around::default(), Some("a'b")),
        (r#""""a\""""b"#, Around::default(), Some("a\\\"")),
        (r#""""a"#, Around::default(), Some("a")),
        (r#""""""""#, Around::default(), None),
        // Two of an apostrophe are one, but where one before them is open.
        ("'a''b' c", Around::default(), Some("a''b")),
        ("'a'''b' c", Around::default(), Some("a''")),
        ("'a''b' c", open, Some("a")),
        (r#""a""b""#, Around::default(), Some("a")),
        (r"\'a\'\'b", Around::default(), Some("a")),
        // A backtick is a quote of code alone.
        ("`a`b", Around::default(), None),
        ("`a`b", code, Some("a")),
        ("```a`b", code, None),
    ] {
        let found = quoted(text.as_bytes(), around).map(|range| &text[range]);
        assert_eq!(found, value, "{text}");
    }
}

#[test]
fn a_bracket_counts_outside_a_string_only() {
    for (text, end) in [
        (r#"{"a":"it's]"}x"#, (13, true)),
        (r#"{"a":"{"},"x":1"#, (9, true)),
        (r#"[{"a":[1]},2]x"#, (13, true)),
        // The string the object is written in ends before the object does.
        (r#"{\\\"a\\\":1\",x}"#, (12, false)),
        ("{a", (2, false)),
        ("[[1]", (4, false)),
    ] {
        assert_eq!(balanced(text.as_bytes(), None), end, "{text}");
    }
}

#[test]
fn the_level_of_a_key_ends_a_list_at_the_string_around_it() {
    for (text, level, end) in [
        // The list does not close before the string it is written in does.
        (r#"[1,2"}"#, Some(1), (4, false)),
        (r#"[1,2\"}"}"#, Some(3), (4, false)),
        (r#"[1,2"}"#, None, (6, false)),
        (r#"["a",1]"#, Some(0), (7, true)),
        (r#"[\"a\",1]"#, Some(1), (9, true)),
    ] {
        assert_eq!(balanced(text.as_bytes(), level), end, "{text}");
    }
}

#[test]
fn a_space_and_a_tab_are_space_and_a_line_end_is_not() {
    let space: Vec<u8> = (0..=u8::MAX).filter(|byte| is_space(*byte)).collect();
    assert_eq!(space, b"\t ");
}

#[test]
fn a_word_is_plain_where_a_shell_and_whoever_does_not_know_one_read_it_alike() {
    for (text, length) in [
        ("", Some(0)),
        (" a", Some(0)),
        ("a b", Some(1)),
        ("a;b)|c d", Some(6)),
        ("\"a b\" c", Some(5)),
        ("'a $(b) `c`' d", Some(12)),
        ("\"a\", b", Some(3)),
        ("\"a\"]}, b", Some(3)),
        ("\"a\"", Some(3)),
        ("\"a\";b", Some(3)),
        ("\"a\")b", Some(3)),
        ("$TOKEN b", Some(6)),
        ("${TOKEN} b", Some(8)),
        ("\"$TOKEN\" b", Some(8)),
        // Each of these is more than that, or may be.
        ("a\"b", None),
        ("a'", None),
        (r"a\ b", None),
        ("a`b`", None),
        ("a$b", None),
        ("$(a)", None),
        ("$", None),
        ("${a", None),
        ("${}", None),
        ("$a-b", None),
        ("\"a", None),
        ("\"a\"b", None),
        // A shell reads on through each of these.
        ("\"a\",b", None),
        ("\"a\"]b", None),
        ("\"a\"},]b", None),
        ("\"a\"],|b", None),
        ("\"a\\\"\" b", None),
        (r"'a\' b", None),
        ("\"$(a)\"", None),
        ("\"a `b`\"", None),
        ("$\"a\"", None),
    ] {
        assert_eq!(plain_word(text.as_bytes()), length, "{text}");
    }
}

#[test]
fn a_quote_that_is_open_at_the_end_of_a_line_is_told_from_its_start() {
    let (double, single) = (Some(b'"'), Some(b'\''));
    for (line, open, short, left) in [
        ("a", None, false, None),
        ("a \"b", None, false, double),
        ("a \"b\" 'c", None, false, single),
        ("a\"", double, false, None),
        ("a'", double, false, double),
        ("a\\\" b", double, false, double),
        ("a\\\\\" b", double, false, None),
        // A backslash between single quotes is one that escapes, or is none.
        (r"a\' b", single, false, single),
        (r"a\' b", single, true, None),
    ] {
        assert_eq!(quoting(line.as_bytes(), open, short), left, "{line}");
    }
}
