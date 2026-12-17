use lunarlight_testkit::Seeded;

use super::*;

fn text(value: &str) -> Bare {
    Bare::String(value.to_owned())
}

fn token(value: &str) -> Bare {
    Bare::Token(value.to_owned())
}

fn item(bare: Bare) -> Member {
    Member::Item(Item::new(bare))
}

fn with(bare: Bare, parameters: &[(&str, Bare)]) -> Item {
    Item {
        bare,
        parameters: parameters
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect(),
    }
}

fn decimal(thousandths: i64) -> Bare {
    Bare::Decimal(Decimal::from_thousandths(thousandths).expect("in range"))
}

fn malformed(at: usize) -> StructuredError {
    StructuredError::Malformed { at }
}

#[test]
fn a_signature_input_reads_as_an_inner_list_with_its_parameters() {
    let read = parse_dictionary(
        r#"sig1=("@method" "@target-uri" "content-digest");created=1618884473;keyid="k";alg="ed25519""#,
    );
    assert_eq!(
        read,
        Ok(vec![(
            "sig1".to_owned(),
            Member::InnerList(InnerList {
                items: vec![
                    Item::new(text("@method")),
                    Item::new(text("@target-uri")),
                    Item::new(text("content-digest")),
                ],
                parameters: vec![
                    ("created".to_owned(), Bare::Integer(1_618_884_473)),
                    ("keyid".to_owned(), text("k")),
                    ("alg".to_owned(), text("ed25519")),
                ],
            }),
        )])
    );
}

#[test]
fn every_bare_item_reads() {
    let read = parse_dictionary(
        r#"a=-12, b="q\"s\\", c=tok/en:1, s=*star, d=:aGk=:, e=?0, f=?1, g;p, h=( ), i=(1 2;x);y=?0, j=4.5, k=@-1659578233, l=%"f%c3%bc%c3%bc", m=-0.001"#,
    );
    assert_eq!(
        read,
        Ok(vec![
            ("a".to_owned(), item(Bare::Integer(-12))),
            ("b".to_owned(), item(text("q\"s\\"))),
            ("c".to_owned(), item(token("tok/en:1"))),
            ("s".to_owned(), item(token("*star"))),
            ("d".to_owned(), item(Bare::Bytes(b"hi".to_vec()))),
            ("e".to_owned(), item(Bare::Boolean(false))),
            ("f".to_owned(), item(Bare::Boolean(true))),
            (
                "g".to_owned(),
                Member::Item(with(Bare::Boolean(true), &[("p", Bare::Boolean(true))]))
            ),
            ("h".to_owned(), Member::InnerList(InnerList::default())),
            (
                "i".to_owned(),
                Member::InnerList(InnerList {
                    items: vec![
                        Item::new(Bare::Integer(1)),
                        with(Bare::Integer(2), &[("x", Bare::Boolean(true))]),
                    ],
                    parameters: vec![("y".to_owned(), Bare::Boolean(false))],
                })
            ),
            ("j".to_owned(), item(decimal(4500))),
            ("k".to_owned(), item(Bare::Date(-1_659_578_233))),
            ("l".to_owned(), item(Bare::DisplayString("füü".to_owned()))),
            ("m".to_owned(), item(decimal(-1))),
        ])
    );
}

#[test]
fn a_key_written_again_replaces_its_value_where_it_first_stood() {
    assert_eq!(
        parse_dictionary("a=1;p=1;q=2;p=3, b=2,a=4"),
        Ok(vec![
            ("a".to_owned(), item(Bare::Integer(4))),
            ("b".to_owned(), item(Bare::Integer(2))),
        ])
    );
    assert_eq!(
        parse_item("1;p=1;q=2;p=3"),
        Ok(with(
            Bare::Integer(1),
            &[("p", Bare::Integer(3)), ("q", Bare::Integer(2))]
        ))
    );
}

#[test]
fn lists_read_their_members_in_order() {
    assert_eq!(
        parse_list("sugar, tea, rum"),
        Ok(vec![
            item(token("sugar")),
            item(token("tea")),
            item(token("rum"))
        ])
    );
    assert_eq!(
        parse_list(r#"("foo" "bar");lvl=5, ("baz");lvl=1, 1;a"#),
        Ok(vec![
            Member::InnerList(InnerList {
                items: vec![Item::new(text("foo")), Item::new(text("bar"))],
                parameters: vec![("lvl".to_owned(), Bare::Integer(5))],
            }),
            Member::InnerList(InnerList {
                items: vec![Item::new(text("baz"))],
                parameters: vec![("lvl".to_owned(), Bare::Integer(1))],
            }),
            Member::Item(with(Bare::Integer(1), &[("a", Bare::Boolean(true))])),
        ])
    );
    assert_eq!(parse_list(""), Ok(Vec::new()));
    assert_eq!(parse_list("   "), Ok(Vec::new()));
}

#[test]
fn spaces_around_the_field_and_space_around_commas_are_passed_over() {
    assert_eq!(
        parse_dictionary("  a=1 ,\tb=2  "),
        Ok(vec![
            ("a".to_owned(), item(Bare::Integer(1))),
            ("b".to_owned(), item(Bare::Integer(2))),
        ])
    );
    assert_eq!(parse_dictionary(""), Ok(Vec::new()));
    assert_eq!(parse_item(" ?1 "), Ok(Item::new(Bare::Boolean(true))));
    assert_eq!(
        parse_item("(  1   2 )"),
        Err(malformed(0)),
        "an item is never an inner list"
    );
    assert_eq!(parse_list("(  1   2 )"), parse_list("(1 2)"));
    assert_eq!(
        parse_item("1; a; b=2"),
        Ok(with(
            Bare::Integer(1),
            &[("a", Bare::Boolean(true)), ("b", Bare::Integer(2))]
        ))
    );
}

#[test]
fn numbers_read_within_the_digits_rfc_9651_allows() {
    for (field, bare) in [
        ("0", Bare::Integer(0)),
        ("-0", Bare::Integer(0)),
        ("999999999999999", Bare::Integer(MOST_INTEGER)),
        ("-999999999999999", Bare::Integer(-MOST_INTEGER)),
        ("007", Bare::Integer(7)),
        ("1.5", decimal(1500)),
        ("1.05", decimal(1050)),
        ("1.005", decimal(1005)),
        ("-1.5", decimal(-1500)),
        ("123456789012.123", decimal(123_456_789_012_123)),
        ("-123456789012.123", decimal(-123_456_789_012_123)),
        ("0.000", decimal(0)),
    ] {
        assert_eq!(parse_item(field), Ok(Item::new(bare)), "{field}");
    }
    for (field, at) in [
        ("1234567890123456", 16),
        ("1234567890123.0", 14),
        ("1.1234", 6),
        ("1.", 2),
        ("-", 1),
        ("-a", 1),
        ("--1", 1),
        ("1.5.5", 3),
    ] {
        assert_eq!(parse_item(field), Err(malformed(at)), "{field}");
    }
}

#[test]
fn strings_hold_printable_ascii_and_escape_a_quote_and_a_backslash() {
    assert_eq!(
        parse_item(r#"" !#[]~\"\\""#),
        Ok(Item::new(text(" !#[]~\"\\")))
    );
    for (field, at) in [
        (r#""open"#, 5),
        (r#""bad\n""#, 6),
        ("\"tab\t\"", 5),
        ("\"\u{e9}\"", 2),
        ("\"\u{7f}\"", 2),
        (r#""ends\"#, 6),
    ] {
        assert_eq!(parse_item(field), Err(malformed(at)), "{field}");
    }
}

#[test]
fn tokens_start_with_a_letter_or_a_star() {
    assert_eq!(
        parse_item("a!#$%&'*+-.^_`|~:/9"),
        Ok(Item::new(token("a!#$%&'*+-.^_`|~:/9")))
    );
    assert_eq!(parse_item("Z"), Ok(Item::new(token("Z"))));
    assert_eq!(parse_item("a,b"), Err(malformed(1)));
    assert_eq!(parse_item("!a"), Err(malformed(0)));
}

#[test]
fn byte_sequences_read_with_or_without_padding() {
    for (field, bytes) in [
        (":aGVsbG8=:", &b"hello"[..]),
        (":aGVsbG8:", b"hello"),
        (":aGVsbG9=:", b"hello"),
        ("::", b""),
        (":+/8=:", &[0xfb, 0xff]),
    ] {
        assert_eq!(
            parse_item(field),
            Ok(Item::new(Bare::Bytes(bytes.to_vec()))),
            "{field}"
        );
    }
    for (field, at) in [(":aGk=", 5), (":!!:", 1), (":a:", 3), (":=aGk:", 6)] {
        assert_eq!(parse_item(field), Err(malformed(at)), "{field}");
    }
}

#[test]
fn booleans_dates_and_display_strings_read_as_rfc_9651_writes_them() {
    assert_eq!(parse_item("?0"), Ok(Item::new(Bare::Boolean(false))));
    assert_eq!(parse_item("@0"), Ok(Item::new(Bare::Date(0))));
    assert_eq!(
        parse_item(r#"%"This is intended for display to %c3%bcsers.""#),
        Ok(Item::new(Bare::DisplayString(
            "This is intended for display to üsers.".to_owned()
        )))
    );
    assert_eq!(
        parse_item(r#"%"%25%22""#),
        Ok(Item::new(Bare::DisplayString("%\"".to_owned())))
    );
    for (field, at) in [
        ("?2", 2),
        ("?", 1),
        ("@1.5", 4),
        ("@", 1),
        ("@a", 1),
        ("%", 1),
        ("%a", 1),
        (r#"%"%C3%BC""#, 5),
        (r#"%"%c""#, 5),
        (r#"%"%g0""#, 5),
        (r#"%"%0g""#, 5),
        (r#"%"%ff""#, 6),
        ("%\"\u{e9}\"", 3),
        (r#"%"open"#, 6),
    ] {
        assert_eq!(parse_item(field), Err(malformed(at)), "{field}");
    }
}

#[test]
fn what_is_not_in_the_grammar_is_refused_where_reading_stopped() {
    for (field, at) in [
        ("A=1", 0),
        ("1a=1", 0),
        ("a=1,", 4),
        ("a=1, ", 4),
        ("a=1 b=2", 4),
        ("a=@", 3),
        ("a=", 2),
        ("a=1;", 4),
        ("a=1;P=1", 4),
        ("a=1;p=@", 7),
        ("a=(1);P", 6),
        ("a=(@)", 4),
        ("a=(1 2", 6),
        ("a=(1\"x\")", 4),
        ("a=,b=1", 2),
        ("\ta=1", 0),
    ] {
        assert_eq!(parse_dictionary(field), Err(malformed(at)), "{field}");
    }
    for (field, at) in [("1,", 2), ("1 2", 2), ("1,,2", 2), (",1", 0)] {
        assert_eq!(parse_list(field), Err(malformed(at)), "{field}");
    }
    assert_eq!(parse_item("1 2"), Err(malformed(1)));
    assert_eq!(parse_item(""), Err(malformed(0)));
    assert_eq!(parse_item("  ?1 x"), Err(malformed(4)));
}

#[test]
fn a_field_written_reads_back_as_itself() {
    for field in [
        r#"sig1=("@method" "@path";req);created=1;keyid="k\"\\", flag, off=?0;x"#,
        r#"a=:aGk=:, b=tok:/en, c=-1.25;d=@3, e=%"f%c3%bc%25%22", f=("x");y"#,
        "g=(), h=1.0, i=123456789012.999",
    ] {
        let read = parse_dictionary(field).expect("it reads");
        assert_eq!(write_dictionary(&read).as_deref(), Ok(field));
    }
    for field in ["1, (2 3);x=?0, a;b=\"c\"", ""] {
        let read = parse_list(field).expect("it reads");
        assert_eq!(write_list(&read).as_deref(), Ok(field));
    }
}

#[test]
fn each_value_is_written_as_rfc_9651_writes_it() {
    for (bare, written) in [
        (Bare::Integer(-3), "-3"),
        (text("a\"b\\c"), "\"a\\\"b\\\\c\""),
        (token("t:1"), "t:1"),
        (Bare::Bytes(b"hello".to_vec()), ":aGVsbG8=:"),
        (Bare::Boolean(false), "?0"),
        (Bare::Boolean(true), "?1"),
        (decimal(1500), "1.5"),
        (decimal(-10), "-0.01"),
        (decimal(2000), "2.0"),
        (decimal(0), "0.0"),
        (decimal(123), "0.123"),
        (Bare::Date(1_659_578_233), "@1659578233"),
        (
            Bare::DisplayString("ü \u{7f}".to_owned()),
            "%\"%c3%bc %7f\"",
        ),
    ] {
        assert_eq!(bare.write().as_deref(), Ok(written), "{bare:?}");
    }
    let inner = Member::InnerList(InnerList {
        items: vec![
            Item::new(text("@method")),
            with(text("@path"), &[("req", Bare::Boolean(true))]),
        ],
        parameters: vec![
            ("created".to_owned(), Bare::Integer(5)),
            ("flag".to_owned(), Bare::Boolean(true)),
            ("off".to_owned(), Bare::Boolean(false)),
        ],
    });
    assert_eq!(
        inner.write().as_deref(),
        Ok(r#"("@method" "@path";req);created=5;flag;off=?0"#)
    );
    assert_eq!(item(Bare::Integer(1)).write().as_deref(), Ok("1"));
    assert_eq!(InnerList::default().write().as_deref(), Ok("()"));
    assert_eq!(
        with(Bare::Integer(1), &[("a", Bare::Boolean(true))])
            .write()
            .as_deref(),
        Ok("1;a")
    );
}

#[test]
fn a_dictionary_writes_true_as_its_key_alone_and_any_other_value_after_an_equals_sign() {
    let dictionary = vec![
        ("a".to_owned(), item(Bare::Boolean(true))),
        (
            "b".to_owned(),
            Member::Item(with(Bare::Boolean(true), &[("c", Bare::Integer(1))])),
        ),
        ("d".to_owned(), item(Bare::Boolean(false))),
        (
            "e".to_owned(),
            Member::InnerList(InnerList {
                items: vec![Item::new(Bare::Boolean(true))],
                parameters: Vec::new(),
            }),
        ),
    ];
    assert_eq!(
        write_dictionary(&dictionary).as_deref(),
        Ok("a, b;c=1, d=?0, e=(?1)")
    );
}

#[test]
fn a_value_rfc_9651_cannot_write_is_refused() {
    for bare in [
        Bare::Integer(MOST_INTEGER + 1),
        Bare::Integer(-MOST_INTEGER - 1),
        Bare::Date(MOST_INTEGER + 1),
        text("caf\u{e9}"),
        text("line\n"),
        text("\u{7f}"),
        token(""),
        token("1a"),
        token("a b"),
        token("a\u{e9}"),
    ] {
        assert_eq!(bare.write(), Err(StructuredError::Unwritable), "{bare:?}");
    }
    assert_eq!(
        Bare::Integer(MOST_INTEGER).write().as_deref(),
        Ok("999999999999999")
    );
    assert_eq!(token("*").write().as_deref(), Ok("*"));
    for key in ["", "A", "1a", "a b", "a\u{e9}"] {
        let dictionary = vec![(key.to_owned(), item(Bare::Integer(1)))];
        assert_eq!(
            write_dictionary(&dictionary),
            Err(StructuredError::Unwritable),
            "{key}"
        );
        let parameter = with(Bare::Integer(1), &[(key, Bare::Integer(1))]);
        assert_eq!(parameter.write(), Err(StructuredError::Unwritable), "{key}");
    }
    let parameter = with(Bare::Integer(1), &[("*a-1_.*", Bare::Integer(1))]);
    assert_eq!(parameter.write().as_deref(), Ok("1;*a-1_.*=1"));
    let deep = vec![Member::InnerList(InnerList {
        items: vec![Item::new(token("1"))],
        parameters: Vec::new(),
    })];
    assert_eq!(write_list(&deep), Err(StructuredError::Unwritable));
    let late = vec![Member::InnerList(InnerList {
        items: Vec::new(),
        parameters: vec![("A".to_owned(), Bare::Integer(1))],
    })];
    assert_eq!(write_list(&late), Err(StructuredError::Unwritable));
    let nested = vec![("a".to_owned(), item(token("1")))];
    assert_eq!(write_dictionary(&nested), Err(StructuredError::Unwritable));
}

#[test]
fn a_decimal_holds_twelve_digits_before_its_point() {
    assert_eq!(
        Decimal::from_thousandths(999_999_999_999_999).map(Decimal::thousandths),
        Some(999_999_999_999_999)
    );
    assert_eq!(
        Decimal::from_thousandths(-999_999_999_999_999).map(Decimal::thousandths),
        Some(-999_999_999_999_999)
    );
    assert_eq!(Decimal::from_thousandths(1_000_000_000_000_000), None);
    assert_eq!(Decimal::from_thousandths(-1_000_000_000_000_000), None);
    assert_eq!(Decimal::from_thousandths(i64::MIN), None);
}

#[test]
fn a_parameter_is_found_by_its_key() {
    let item = with(
        text("v"),
        &[("a", Bare::Integer(1)), ("b", Bare::Integer(2))],
    );
    assert_eq!(item.parameter("b"), Some(&Bare::Integer(2)));
    assert_eq!(item.parameter("c"), None);
    let list = InnerList {
        items: Vec::new(),
        parameters: vec![("keyid".to_owned(), text("k"))],
    };
    assert_eq!(list.parameter("keyid"), Some(&text("k")));
    assert_eq!(list.parameter("alg"), None);
}

#[test]
fn a_value_s_debug_shows_no_text_it_holds() {
    let shown = format!(
        "{:?}",
        [
            text("hunter2"),
            token("hunter2"),
            Bare::Bytes(b"hunter2".to_vec()),
            Bare::DisplayString("hunter2".to_owned()),
        ]
    );
    assert!(!shown.contains("hunter2"), "{shown}");
    assert_eq!(
        shown,
        "[String([REDACTED], 7 bytes), Token([REDACTED], 7 bytes), \
         Bytes([REDACTED], 7 bytes), DisplayString([REDACTED], 7 bytes)]"
    );
    assert_eq!(format!("{:?}", text("a")), "String([REDACTED], 1 byte)");
    assert_eq!(
        format!(
            "{:?}",
            [
                Bare::Integer(-2),
                decimal(2500),
                Bare::Boolean(true),
                Bare::Date(9)
            ]
        ),
        "[Integer(-2), Decimal(2.5), Boolean(true), Date(9)]"
    );
}

#[test]
fn an_error_says_why_and_where_and_never_what_the_field_holds() {
    assert_eq!(
        malformed(4).to_string(),
        "the field is not written as RFC 9651 writes one, at byte 4"
    );
    assert_eq!(
        StructuredError::Unwritable.to_string(),
        "the value is not one RFC 9651 can write"
    );
    assert_eq!(
        [malformed(4).kind(), StructuredError::Unwritable.kind()],
        ["malformed", "unwritable"]
    );
}

#[test]
fn an_error_names_the_byte_where_reading_stopped_and_none_for_a_value_unwritten() {
    assert_eq!(
        [
            malformed(4).at(),
            malformed(0).at(),
            StructuredError::Unwritable.at()
        ],
        [Some(4), Some(0), None]
    );
}

/// A bare item of any type, drawn from `draw`, which is the same on every
/// run, so a case that fails fails again.
fn drawn_bare(draw: &mut Seeded) -> Bare {
    let printable: Vec<char> = (' '..='~').collect();
    match draw.below(8) {
        0 => Bare::Integer(
            i64::try_from(draw.number() % 1_999_999_999_999_999)
                .unwrap()
                .saturating_sub(MOST_INTEGER),
        ),
        1 => decimal(
            i64::try_from(draw.number() % 1_999_999_999_999_999)
                .unwrap()
                .saturating_sub(999_999_999_999_999),
        ),
        2 => text(
            &(0..draw.below(12))
                .map(|_| printable[draw.below(95)])
                .collect::<String>(),
        ),
        3 => token(&format!("t{}", draw.below(1000))),
        4 => Bare::Bytes(
            (0..draw.below(9))
                .map(|_| u8::try_from(draw.below(256)).unwrap())
                .collect(),
        ),
        5 => Bare::Boolean(draw.below(2) == 0),
        6 => Bare::Date(i64::try_from(draw.number() % 1_000_000_000_000).unwrap()),
        _ => Bare::DisplayString(
            (0..draw.below(6))
                .filter_map(|_| char::from_u32(u32::try_from(draw.below(0x1_0000)).unwrap()))
                .collect(),
        ),
    }
}

/// An item with up to two parameters, drawn as [`drawn_bare`] draws.
fn drawn_item(draw: &mut Seeded) -> Item {
    let bare = drawn_bare(draw);
    let parameters = (0..draw.below(3))
        .map(|at| (format!("p{at}"), drawn_bare(draw)))
        .collect();
    Item { bare, parameters }
}

#[test]
fn every_value_written_reads_back_as_itself() {
    let mut draw = Seeded::new(0x2545_f491_4f6c_dd1d);
    for _ in 0..2000 {
        let dictionary: Dictionary = (0..draw.below(4))
            .map(|at| {
                let member = if draw.below(3) == 0 {
                    Member::InnerList(InnerList {
                        items: (0..draw.below(3)).map(|_| drawn_item(&mut draw)).collect(),
                        parameters: drawn_item(&mut draw).parameters,
                    })
                } else {
                    Member::Item(drawn_item(&mut draw))
                };
                (format!("k{at}"), member)
            })
            .collect();
        let written = write_dictionary(&dictionary).expect("it is written");
        assert_eq!(parse_dictionary(&written), Ok(dictionary), "{written}");
    }
}
