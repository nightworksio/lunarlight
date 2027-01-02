use super::*;

fn error(value: &str) -> (&'static str, crate::Span) {
    let error = PluralForms::parse(value).unwrap_err();
    (error.kind(), error.span())
}

#[test]
fn the_fields_are_read_in_either_order_with_or_without_the_last_semicolon() {
    let english = PluralForms::parse("nplurals=2; plural=(n != 1);").unwrap();
    assert_eq!(english.nplurals(), 2);
    assert_eq!(english, PluralForms::default());
    for same in [
        "plural=n != 1; nplurals=2",
        " nplurals=\t2 ;plural= n!=1 ; ",
        "nplurals=02;;; plural=n != 1;;",
    ] {
        assert_eq!(PluralForms::parse(same), Ok(english.clone()), "{same}");
    }
}

#[test]
fn a_field_that_gettext_would_not_find_is_refused_where_it_is() {
    let long = format!(
        "nplurals=2; plural={}n",
        " ".repeat(PluralForms::MOST_BYTES)
    );
    let longest = format!(
        "nplurals=2; plural={}n",
        " ".repeat(PluralForms::MOST_BYTES - 20)
    );
    assert!(PluralForms::parse(&longest).is_ok());
    for (value, kind, span) in [
        (long.as_str(), "too_long", 0..long.len()),
        (" nplurals = 2; plural=n", "syntax_error", 9..10),
        ("nplurals=2; plural", "syntax_error", 18..18),
        ("nplurals=; plural=n", "syntax_error", 9..9),
        ("nplurals=", "syntax_error", 9..9),
        ("nplurals=+2; plural=n", "syntax_error", 9..10),
        ("nplurals=2x; plural=n", "syntax_error", 10..11),
        ("nplurals=2 é; plural=n", "syntax_error", 11..13),
        ("nplurals=2; =n", "syntax_error", 12..13),
        ("nplurals=2; plural=n +", "syntax_error", 22..22),
        ("nplurals=2; plural=n + ;", "syntax_error", 23..23),
        ("nplurals=0; plural=0", "forms_out_of_range", 9..10),
        ("nplurals=7; plural=0", "forms_out_of_range", 9..10),
        (
            "nplurals=99999999999999999999; plural=0",
            "forms_out_of_range",
            9..29,
        ),
        ("nplurals=2; plurals=n", "unknown_field", 12..19),
        ("Nplurals=2; plural=n", "unknown_field", 0..8),
        (
            "nplurals=2; plural=n; nplurals=3",
            "duplicate_field",
            22..30,
        ),
        ("plural=n; nplurals=2; plural=0", "duplicate_field", 22..28),
        ("nplurals=2", "missing_plural", 10..10),
        ("plural=n;", "missing_nplurals", 9..9),
        ("", "missing_nplurals", 0..0),
    ] {
        assert_eq!(error(value), (kind, span), "{value}");
    }
    assert!(PluralForms::parse("nplurals=6; plural=0").is_ok());
    assert!(PluralForms::parse("nplurals=1; plural=0").is_ok());
}

#[test]
fn the_field_is_found_in_a_header_and_its_places_are_in_the_header() {
    let header = "Project-Id-Version: x\nLanguage: fr\nPlural-Forms: nplurals=2; plural=(n > 1);\n";
    let french = PluralForms::from_header(header).unwrap().unwrap();
    assert_eq!(french.to_string(), "nplurals=2; plural=n > 1;");
    let lower = PluralForms::from_header(" plural-forms\t:nplurals=1; plural=0;");
    assert_eq!(lower.unwrap().unwrap().nplurals(), 1);
    for none in [
        "",
        "Language: nl\n",
        "Plural-Forms\nnplurals=3",
        "X-Plural-Forms: x",
    ] {
        assert_eq!(PluralForms::from_header(none), Ok(None), "{none}");
    }
    let wrong = PluralForms::from_header("Language: fr\nPlural-Forms: nplurals=2; plural=n >;\n");
    let wrong = wrong.unwrap_err();
    assert_eq!((wrong.kind(), wrong.span()), ("syntax_error", 49..49));
    assert_eq!(wrong.place(), crate::Place::at(49, 2));
    assert_eq!(wrong.to_string(), "line 2: an operand should be here");
    let twice = "Plural-Forms: nplurals=1; plural=0;\n  Plural-Forms : nplurals=1; plural=0;";
    let twice = PluralForms::from_header(twice).unwrap_err();
    assert_eq!((twice.kind(), twice.span()), ("duplicate_field", 38..50));
    assert_eq!(twice.place().line(), 2);
    // gettext ends a line of a header at `\n` alone, so a lone `\r` is
    // on the line of what is around it.
    let returned = PluralForms::from_header("Plural-Forms: plural=n;\rnplurals=0").unwrap_err();
    assert_eq!(returned.kind(), "unknown_field");
    assert_eq!(returned.place(), crate::Place::at(23, 1));
    let long = format!("Plural-Forms:{}", " ".repeat(PluralForms::MOST_BYTES + 1));
    let long = PluralForms::from_header(&format!("A: b\n{long}")).unwrap_err();
    let end = 18 + PluralForms::MOST_BYTES + 1;
    assert_eq!((long.kind(), long.span()), ("too_long", 18..end));
    let longest = format!(
        "Plural-Forms:nplurals=1; plural=0{}",
        " ".repeat(PluralForms::MOST_BYTES - 20)
    );
    let longest = PluralForms::from_header(&longest).unwrap().unwrap();
    assert_eq!(longest.to_string(), "nplurals=1; plural=0;");
}

#[test]
fn the_longest_value_has_room_for_the_largest_expression_as_it_is_written() {
    assert_eq!(FRAME.len(), 20);
    assert_eq!(PluralForms::MOST_BYTES, 5140);
    for forms in 1..=PluralForms::MOST_FORMS {
        let least = PluralForms::parse(&format!("nplurals={forms};plural=n")).unwrap();
        assert_eq!(least.to_string().len(), FRAME.len() + 1);
    }
    let largest = u64::MAX.to_string();
    assert_eq!(largest.len(), Node::MOST_WIDTH);
    let either = format!("{largest}||").repeat(127);
    let close = format!("nplurals=6;plural={either}{largest}");
    assert_eq!(close.len(), 2832);
    let read = PluralForms::parse(&close).unwrap();
    let written = read.to_string();
    assert_eq!(written.len(), 3088);
    assert!(written.ends_with(" || 18446744073709551615 || 18446744073709551615;"));
    assert_eq!(PluralForms::parse(&written), Ok(read));
}

#[test]
fn what_is_written_reads_back_as_the_same() {
    for value in [
        "nplurals=3; plural=n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<12 || n%100>14) ? 1 : 2;",
        "nplurals=1; plural=0;",
        "nplurals=6; plural=n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : n%100>=3 && n%100<=10 ? 3 : n%100>=11 ? 4 : 5;",
    ] {
        let read = PluralForms::parse(value).unwrap();
        assert_eq!(PluralForms::parse(&read.to_string()), Ok(read));
    }
    let russian = PluralForms::parse(
        "nplurals=3; plural=n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<12 || n%100>14) ? 1 : 2;",
    );
    assert_eq!(
        russian.unwrap().to_string(),
        "nplurals=3; plural=n % 10 == 1 && n % 100 != 11 ? 0 : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 12 || n % 100 > 14) ? 1 : 2;"
    );
    assert_eq!(
        PluralForms::default().to_string(),
        "nplurals=2; plural=n != 1;"
    );
}

#[test]
fn a_count_without_a_form_takes_the_first_as_in_gettext() {
    let forms = |value: &str| PluralForms::parse(value).unwrap();
    let identity = forms("nplurals=2; plural=n;");
    assert_eq!([0, 1, 2, 3].map(|count| identity.form(count)), [0, 1, 0, 0]);
    assert_eq!(identity.evaluate(3), Ok(3));
    let wrapped = forms("nplurals=2; plural=n - 1;");
    assert_eq!(wrapped.evaluate(0), Ok(u64::MAX));
    assert_eq!([0, 1, 2].map(|count| wrapped.form(count)), [0, 0, 1]);
    let divided = forms("nplurals=2; plural=n == 1 ? 1 : 1 / (n - 2);");
    assert_eq!(divided.evaluate(2), Err(EvaluationError::DivisionByZero));
    assert_eq!([1, 2, 3].map(|count| divided.form(count)), [1, 0, 1]);
    let deep = forms(&format!(
        "nplurals=2; plural=n > 1 ? 1 : n{};",
        " + 0".repeat(99)
    ));
    assert_eq!(deep.evaluate(0), Err(EvaluationError::TooDeep));
    assert_eq!([0, 2].map(|count| deep.form(count)), [0, 1]);
    assert_eq!(deep.form(u64::MAX), 1);
}

#[test]
fn a_count_is_read_from_decimal_digits_alone_and_anything_else_is_refused_quoted() {
    for (text, count) in [
        ("0", 0),
        ("1", 1),
        ("007", 7),
        ("18446744073709551615", u64::MAX),
    ] {
        assert_eq!(PluralForms::count(text), Ok(count));
    }
    let rule = "is no count: a count is a whole number from 0 to 18446744073709551615, in decimal";
    for (text, quoted) in [
        ("", r#""""#),
        ("+1", r#""+1""#),
        ("-1", r#""-1""#),
        (" 1", r#"" 1""#),
        ("1.0", r#""1.0""#),
        ("1e3", r#""1e3""#),
        ("18446744073709551616", r#""18446744073709551616""#),
        ("1\u{1}", r#""1\u{1}""#),
        ("\u{200b}", r#""\u{200b}""#),
        ("\"1\\\n", r#""\"1\\\n""#),
        ("\u{661}", "\"\u{661}\""),
    ] {
        let refused = PluralForms::count(text).unwrap_err();
        assert_eq!(refused.kind(), "not_a_count");
        assert_eq!(refused.text(), text);
        assert_eq!(refused.to_string(), format!("{quoted} {rule}"));
    }
}

#[test]
fn an_expression_says_how_the_form_of_a_count_goes_on() {
    for (plural, turns) in [
        ("0", Some((1, 0))),
        ("n % 10", Some((10, 0))),
        ("!(n % 2)", Some((2, 0))),
        ("n == 1", Some((1, 2))),
        ("1 == n", Some((1, 2))),
        ("n != 2", Some((1, 3))),
        ("n < 5", Some((1, 6))),
        ("5 > n", Some((1, 6))),
        ("n <= 7", Some((1, 8))),
        ("n >= 3", Some((1, 4))),
        ("n % 10 + 1", Some((10, 0))),
        ("n % 4 == 1 || n % 6 == 1", Some((24, 0))),
        ("n % 100 == 1 && n % 10 == 1", Some((100, 0))),
        ("n == 9 ? 0 : n % 10", Some((10, 10))),
        ("n % 10 ? n == 9 : 0", Some((10, 10))),
        ("n % 10 ? 0 : n == 9", Some((10, 10))),
        ("n", None),
        ("!n", None),
        ("n * 2", None),
        ("n / 2", None),
        ("n + 1 == 2", None),
        ("n - 1", None),
        ("n && 1", None),
        ("n ? 0 : 1", None),
        ("n == 1 ? n : 0", None),
        ("n == 1 ? 0 : n", None),
    ] {
        let forms = PluralForms::parse(&format!("nplurals=6; plural={plural}")).unwrap();
        assert_eq!(forms.turns(), turns, "{plural}");
    }
}

#[test]
fn a_period_of_two_is_the_one_the_other_divides_or_their_product() {
    for (one, other, both) in [
        (4, 2, 4),
        (2, 4, 4),
        (10, 100, 100),
        (100, 10, 100),
        (7, 7, 7),
        (1, 9, 9),
        (3, 4, 12),
        (4, 6, 24),
        (u64::MAX, 2, u64::MAX),
    ] {
        assert_eq!(common(one, other), both, "{one} and {other}");
    }
}
