//! A known value written by its name, or as a text of its own.

use super::*;
use crate::rules::MOST_READINGS;
use crate::rules::marked::Showing;

fn named(known: Vec<Secret<String>>) -> Redactor {
    Redactor::builder()
        .named_known(true)
        .known(known)
        .build()
        .unwrap()
}

/// `text` redacted, checked to be redacted once however often it is, and
/// to be answered the same by a stream wherever it is cut.
fn named_text(redactor: &Redactor, text: &str) -> (String, Vec<(String, u64)>) {
    let mut report = Report::default();
    let once = redactor.text_reported(text, &mut report).into_owned();
    let mut again = Report::default();
    assert_eq!(redactor.text_reported(&once, &mut again), once);
    assert!(again.is_empty(), "{again:?}");
    for cut in 0..=text.len() {
        let mut stream = redactor.stream();
        let mut out = stream.push(&text.as_bytes()[..cut]);
        out.extend(stream.push(&text.as_bytes()[cut..]));
        out.extend(stream.finish());
        assert_eq!(String::from_utf8(out).unwrap(), once, "cut at {cut}");
    }
    let fired = report.iter().map(|(rule, times)| (rule.to_owned(), times));
    (once, fired.collect())
}

#[test]
fn a_named_known_value_is_written_by_its_name() {
    let redactor = named(vec![
        Secret::named("SMTP_PASSWORD", "hunter2"),
        Secret::named("db.url-2", "swordfish"),
        Secret::new("opensesame"),
    ]);
    assert_eq!(
        named_text(&redactor, "mail hunter2, db swordfish, door opensesame"),
        (
            "mail [REDACTED:SMTP_PASSWORD], db [REDACTED:db.url-2], door [REDACTED]".to_owned(),
            fired(&[
                ("known", 1),
                ("known:SMTP_PASSWORD", 1),
                ("known:db.url-2", 1)
            ])
        )
    );
    let unnamed = Redactor::builder()
        .known(vec![Secret::named("SMTP_PASSWORD", "hunter2")])
        .build()
        .unwrap();
    assert_eq!(unnamed.text("mail hunter2"), "mail [REDACTED]");
}

#[test]
fn a_name_that_cannot_be_shown_is_written_as_the_marker() {
    let long = "N".repeat(65);
    for name in [
        "",
        "a name",
        "DB:URL",
        "DB]",
        "[DB",
        "DB\nURL",
        "D\u{e9}B",
        long.as_str(),
    ] {
        let redactor = named(vec![Secret::named(name, "hunter2")]);
        assert_eq!(
            named_text(&redactor, "a hunter2").0,
            "a [REDACTED]",
            "{name:?}"
        );
    }
    let longest = "N".repeat(64);
    let redactor = named(vec![Secret::named(longest.as_str(), "hunter2")]);
    assert_eq!(
        named_text(&redactor, "a hunter2").0,
        format!("a [REDACTED:{longest}]")
    );
}

#[test]
fn a_marker_names_the_values_in_it_only_where_they_have_one_name() {
    let redactor = named(vec![
        Secret::named("ONE", "abcdef"),
        Secret::named("TWO", "defghi"),
        Secret::named("ONE", "xyz123"),
        Secret::new("uvw789"),
    ]);
    assert_eq!(named_text(&redactor, "a abcdefghi b").0, "a [REDACTED] b");
    assert_eq!(
        named_text(&redactor, "a abcdef b xyz123").0,
        "a [REDACTED:ONE] b [REDACTED:ONE]"
    );
    assert_eq!(
        named_text(&redactor, "a xyz123uvw789").0,
        "a [REDACTED:ONE][REDACTED]"
    );
    let overlapping = named(vec![
        Secret::named("ONE", "abcdef"),
        Secret::named("ONE", "cdefgh"),
        Secret::new("ghijkl"),
    ]);
    assert_eq!(named_text(&overlapping, "abcdefgh").0, "[REDACTED:ONE]");
    assert_eq!(named_text(&overlapping, "abcdefghijkl").0, "[REDACTED]");
}

#[test]
fn what_a_key_or_a_shape_takes_with_a_named_value_is_named_by_it() {
    let token = joined("ghp_<>n0tAr3al<>T0k3nF0rAnyR3p0s1t0ryXyZAbcd");
    let redactor = Redactor::builder()
        .named_known(true)
        .known(vec![
            Secret::named("GITHUB_TOKEN", token.as_str()),
            Secret::named("DB", "hunter2"),
        ])
        .build()
        .unwrap();
    let (text, report) = named_text(&redactor, &format!("t {token} password=hunter2 x"));
    assert_eq!(text, "t [REDACTED:GITHUB_TOKEN] password=[REDACTED:DB] x");
    assert_eq!(report, fired(&[("known:DB", 1), ("known:GITHUB_TOKEN", 1)]));
    assert_eq!(
        named_text(&redactor, "password=s3cr3tvalue").0,
        "password=[REDACTED]"
    );
}

#[test]
fn a_named_marker_already_there_is_a_wall_and_is_taken_for_nothing() {
    let redactor = named(vec![
        Secret::named("DB", "hunter2"),
        Secret::new("REDACTED:DB"),
    ]);
    assert_eq!(
        named_text(&redactor, "[REDACTED:DB] hunter2 REDACTED:DB").0,
        "[REDACTED:DB] [REDACTED:DB] [REDACTED]"
    );
    assert_eq!(
        taken(&redactor, "[REDACTED:DB] hunter2 x hunter2"),
        ["hunter2", "hunter2"]
    );
    assert_eq!(redactor.text("[REDACTED:OTHER]"), "[REDACTED:OTHER]");
}

#[test]
fn a_marker_of_ones_own_that_shares_text_with_a_named_one_is_one_wall_with_it() {
    let redactor = Redactor::builder()
        .marker("DB]")
        .named_known(true)
        .known(vec![
            Secret::named("DB", "hunter2"),
            Secret::new("swordfish"),
        ])
        .build()
        .unwrap();
    assert_eq!(
        named_text(&redactor, "a hunter2 b swordfish").0,
        "a [REDACTED:DB] b DB]"
    );
    assert_eq!(
        redactor.text("[REDACTED:DB] DB] hunter2"),
        "[REDACTED:DB] DB] [REDACTED:DB]"
    );
}

#[test]
fn a_line_left_after_the_last_reading_is_written_as_the_marker() {
    let marks = Rules::new(
        "[X]",
        &[Secret::named("DB", "hunter2")],
        Showing::by_name(true),
        Keys::none(),
        Vec::new(),
        None,
        None,
    )
    .unwrap();
    let mut report = Report::default();
    let written = marks.redacted(b"hunter2 and more", MOST_READINGS, &mut report);
    assert_eq!(written.as_deref(), Some(b"[X]".as_slice()));
}

/// The values of `known`, each replaced by the text beside them.
fn replacing(known: &[(&str, &[(&str, &str)])]) -> Result<Redactor, RuleError> {
    let secrets = |known: &[(&str, &str)]| -> Vec<Secret<String>> {
        known
            .iter()
            .map(|(name, value)| Secret::named(*name, *value))
            .collect()
    };
    known
        .iter()
        .fold(
            Redactor::builder().known(vec![Secret::named("PLAIN", "abcd")]),
            |builder, (text, known)| builder.known_as(text, secrets(known)),
        )
        .build()
}

#[test]
fn a_known_value_is_replaced_by_a_text_of_its_own() {
    let redactor = replacing(&[
        ("<gone>", &[("A", "hunter2"), ("B", "cdef")]),
        ("<host>", &[("C", "fghi"), ("D", "x\ny")]),
    ])
    .unwrap();
    for (text, expected) in [
        ("a hunter2 b", "a <gone> b"),
        ("a hunter%32 b", "a <gone> b"),
        ("abcd fghi cdef", "[REDACTED] <host> <gone>"),
        ("x\ny", "<host>"),
        // What a key takes beside one changes nothing.
        ("password=hunter2x", "password=<gone>"),
        // Values that are written otherwise overlap: the marker.
        ("abcdef", "[REDACTED]"),
        ("cdefghi", "[REDACTED]"),
        ("password=<gone> <host>", "password=<gone> <host>"),
    ] {
        let once = redactor.text(text).into_owned();
        assert_eq!(once, expected, "{text}");
        assert_eq!(redactor.text(&once), once, "{text}");
        for size in 1..=text.len() {
            let mut stream = redactor.stream();
            let mut out: Vec<u8> = Vec::new();
            for piece in text.as_bytes().chunks(size) {
                out.extend(stream.push(piece));
            }
            out.extend(stream.finish());
            assert_eq!(out, expected.as_bytes(), "{text} by {size}");
        }
    }
    let (_, report) = {
        let mut report = Report::default();
        let text = redactor.text_reported("hunter2", &mut report).into_owned();
        (text, report)
    };
    assert_eq!(report.count("known:A"), 1);
    let mut value = json!({ "password": "<gone>", "note": "hunter2" });
    redactor.value(&mut value).unwrap();
    assert_eq!(value, json!({ "password": "<gone>", "note": "<gone>" }));
    assert!(redactor.is_marker("<gone>"));
    assert!(!redactor.is_marker("<gone"));
}

#[test]
fn a_value_with_a_text_of_its_own_is_written_so_whatever_else_is_asked() {
    let key = MarkerKey::new(Secret::new(vec![7; MarkerKey::SHORTEST])).unwrap();
    let secrets = || vec![Secret::named("A", "hunter2")];
    let redactor = Redactor::builder()
        .named_known(true)
        .marker_key(key)
        .known(secrets())
        .known_as("<gone>", secrets())
        .build()
        .unwrap();
    assert_eq!(redactor.text("hunter2"), "<gone>");
    // The marker itself is a text like any other, and says nothing of its own.
    let same = replacing(&[("[REDACTED]", &[("A", "hunter2")])]).unwrap();
    assert_eq!(same.text("hunter2 abcd"), "[REDACTED] [REDACTED]");
}

#[test]
fn a_text_that_cannot_replace_a_value_is_refused_and_not_told() {
    for text in [
        "",
        "  ",
        "ab",
        "***",
        "a\nb",
        "xyx",
        // As the marker begins or ends, or as another replacement does.
        "x[RED",
        "]abc",
        "[REDACTED",
        "[REDACTED]x",
        "<gone>x",
        "x<gone>",
        "x<go",
        "ne>x",
        // One that holds a known value, its own, another's, or one escaped.
        "<hunter2>",
        "<abcd>",
        "<hunter%32>",
    ] {
        let refused = replacing(&[("<gone>", &[("A", "hunter2")]), (text, &[("B", "second")])]);
        let error = refused.unwrap_err();
        assert_eq!(error, RuleError::Replacement, "{text}");
        assert!(!error.to_string().contains("hunter"));
    }
    let builder = Redactor::builder().known_as("<hunter2>", vec![Secret::new("hunter2")]);
    assert!(!format!("{builder:?}").contains("hunter2"));
}

#[test]
fn a_known_value_too_short_is_shown_and_told_of() {
    let short = |shortest: usize| {
        Redactor::builder()
            .known(vec![
                Secret::named("ONE", "a"),
                Secret::new("bc"),
                Secret::named("BLANK", " "),
                Secret::named("LONG", "def"),
            ])
            .known_as("<gone>", vec![Secret::named("OWN", "\u{e9}\u{e9}")])
            .shortest_known(NonZeroUsize::new(shortest).unwrap())
            .build()
            .unwrap()
    };
    let out = |shortest| -> Vec<Option<String>> { short(shortest).left_out().to_vec() };
    assert_eq!(out(1).len(), 0);
    assert_eq!(out(2), [Some("ONE".to_owned())]);
    let all = [Some("ONE".to_owned()), None, Some("OWN".to_owned())];
    assert_eq!(out(3), all);
    assert_eq!(short(3).handing(&[]).unwrap().left_out(), all);
    assert_eq!(
        short(3).text("a bc def \u{e9}\u{e9}"),
        "a bc [REDACTED] \u{e9}\u{e9}"
    );
    assert_eq!(short(2).text("a \u{e9}\u{e9}"), "a <gone>");
}
