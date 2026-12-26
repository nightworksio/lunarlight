use lunarlight_testkit::FakeRandom;
use serde_json::json;

use super::*;
use crate::testing::{joined, known, taken};
use crate::{Builder, Keys, Redactor, Report, Shape};

/// The key of these tests and of the vectors.
const KEY: &str = "a key for tests, and for no log!!";

fn key(bytes: &[u8]) -> MarkerKey {
    MarkerKey::new(Secret::new(bytes)).unwrap()
}

fn drawing() -> Builder {
    Redactor::builder().marker_key(key(KEY.as_bytes()))
}

fn drawn(value: &str) -> String {
    key(KEY.as_bytes()).marker(value.as_bytes())
}

/// Known values alone, which a stream reads by its bytes.
fn by_bytes(values: &[&str]) -> Redactor {
    let builder = drawing().keys(Keys::none()).shapes(Vec::new());
    builder.known(known(values)).build().unwrap()
}

/// `text` redacted, checked to be redacted once however often it is, and to
/// come out of a stream the same a byte at a time and cut anywhere.
fn once(redactor: &Redactor, text: &str) -> String {
    let written = redactor.text(text).into_owned();
    let mut report = Report::default();
    assert_eq!(redactor.text_reported(&written, &mut report), written);
    assert_eq!(report, Report::default());
    let bytes = text.as_bytes();
    let cuts = (0..=bytes.len()).map(|cut| vec![&bytes[..cut], &bytes[cut..]]);
    for pieces in cuts.chain([bytes.chunks(1).collect()]) {
        let mut stream = redactor.stream();
        let mut out: Vec<u8> = Vec::new();
        for piece in &pieces {
            out.extend(stream.push(piece));
        }
        out.extend(stream.finish());
        assert_eq!(String::from_utf8(out).unwrap(), written, "{pieces:?}");
    }
    written
}

#[test]
fn a_marker_is_drawn_from_the_value_and_the_key() {
    assert_eq!(drawn("hunter2"), "[REDACTED:~d1c32dd6]");
    assert_eq!(drawn("swordfish"), "[REDACTED:~1d03eece]");
    assert_eq!(drawn(""), "[REDACTED:~e47f2a46]");
    assert_eq!(key(&[7; 32]).marker(b"hunter2"), "[REDACTED:~d42516fa]");
    assert_eq!(key(&[8; 32]).marker(b"hunter2"), "[REDACTED:~74f4adf9]");
    assert_eq!(key(&[7; 100]).marker(b"hunter2"), "[REDACTED:~b9f2db9b]");
    assert_eq!(drawn("hunter2").len(), DRAWN_LENGTH);
}

#[test]
fn a_scheme_before_a_value_is_no_part_of_it() {
    for value in ["Bearer hunter2", "BASIC  hunter2", "dpop \thunter2"] {
        assert_eq!(drawn(value), drawn("hunter2"), "{value}");
    }
    for value in ["hunter2 ", "word hunter2", "Bearer", "Bearer-hunter2"] {
        assert_ne!(drawn(value), drawn("hunter2"), "{value}");
        assert_ne!(drawn(value), drawn(""), "{value}");
    }
}

#[test]
fn a_key_is_as_long_as_the_hash_or_longer_and_shows_nothing() {
    let made = |length: usize| MarkerKey::new(Secret::named("LOG_KEY", vec![b'k'; length]));
    assert_eq!(made(0).unwrap_err(), RuleError::MarkerKey);
    assert_eq!(made(31).unwrap_err(), RuleError::MarkerKey);
    assert_eq!(
        format!("{:?}", made(32).unwrap()),
        "MarkerKey(SharedKey([REDACTED:LOG_KEY]))"
    );
}

#[test]
fn a_key_is_drawn_for_the_process() {
    let random = FakeRandom::of([[7_u8; 32], [8; 32]].concat());
    let one = MarkerKey::random(&random).unwrap();
    assert_eq!(one.marker(b"hunter2"), key(&[7; 32]).marker(b"hunter2"));
    let two = MarkerKey::random(&random).unwrap();
    assert_eq!(two.marker(b"hunter2"), key(&[8; 32]).marker(b"hunter2"));
    assert_eq!(
        MarkerKey::random(&random).unwrap_err().kind(),
        "unavailable"
    );
}

/// A source that gives a byte fewer than it is asked for.
struct Short;

impl Random for Short {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        bytes.fill(7);
        Ok(())
    }

    fn bytes(&self, count: usize) -> Result<Vec<u8>, RandomError> {
        Ok(vec![7; count.saturating_sub(1)])
    }
}

#[test]
fn a_source_that_gives_too_few_bytes_draws_no_key() {
    assert_eq!(
        MarkerKey::random(&Short).unwrap_err(),
        RandomError::Unavailable {
            detail: "the source gave fewer bytes than it was asked for".to_owned()
        }
    );
}

#[test]
fn a_drawn_marker_is_told_from_what_looks_like_one() {
    assert_eq!(drawn_at(b"a [REDACTED:~0189abef] b", 2), Some(2..22));
    assert_eq!(drawn_at(b"[REDACTED:~0189abef]", 0), Some(0..20));
    for text in [
        "[REDACTED:~0189abef",
        "[REDACTED:~0189abe]",
        "[REDACTED:~0189abefa]",
        "[REDACTED:~0189ABEF]",
        "[REDACTED:~0189abeg]",
        "[REDACTED:~0189abe/]",
        "[REDACTED:~0189abe:]",
        "[REDACTED:~0189abe`]",
        "[REDACTED:-0189abef]",
        "[REDACTED]",
        "",
    ] {
        assert_eq!(drawn_at(text.as_bytes(), 0), None, "{text}");
    }
}

#[test]
fn one_secret_has_one_marker_whatever_rule_takes_it_and_wherever_it_stands() {
    let shape = Shape::new("acme", "acme_[a-z]{8}").unwrap();
    let redactor = drawing().shapes(vec![shape]).build().unwrap();
    let marker = drawn("acme_abcdefgh");
    assert_eq!(
        once(
            &redactor,
            "?token=acme_abcdefgh&x=1\nAuthorization: Bearer acme_abcdefgh\nit is acme_abcdefgh"
        ),
        format!("?token={marker}&x=1\nAuthorization: {marker}\nit is {marker}")
    );
    assert_eq!(
        once(&redactor, "password=hunter2 password=swordfish"),
        format!(
            "password={} password={}",
            drawn("hunter2"),
            drawn("swordfish")
        )
    );
    // A number keeps the quotes its marker is written between, and is drawn
    // from without them.
    assert_eq!(
        once(&redactor, "{\"secret\":1234}"),
        format!("{{\"secret\":\"{}\"}}", drawn("1234"))
    );
}

#[test]
fn a_document_has_the_markers_its_text_has() {
    let redactor = drawing().build().unwrap();
    let marker = drawn("hunter2");
    let mut value = json!({
        "password": "hunter2",
        "authorization": "Bearer hunter2",
        "note": "password=hunter2",
        "secret": 1234,
        "client_secret": ["hunter2"],
    });
    let mut report = Report::default();
    redactor.value_reported(&mut value, &mut report).unwrap();
    let written = json!({
        "password": marker,
        "authorization": marker,
        "note": format!("password={marker}"),
        // What is no text is written as the marker.
        "secret": "[REDACTED]",
        "client_secret": "[REDACTED]",
    });
    assert_eq!(value, written);
    assert_eq!(report.total(), 5);

    let mut report = Report::default();
    redactor.value_reported(&mut value, &mut report).unwrap();
    assert_eq!((value, report), (written, Report::default()));
}

#[test]
fn a_text_that_is_more_than_a_marker_is_drawn_from_in_a_document() {
    let more = format!("{}x", drawn("hunter2"));
    let redacted = |builder: Builder, text: &str| {
        let mut value = json!({ "password": text });
        builder.build().unwrap().value(&mut value).unwrap();
        value
    };
    assert_eq!(
        redacted(drawing(), &more),
        json!({ "password": drawn(&more) })
    );
    // Without a key, a drawn marker is a text as any other is.
    assert_eq!(
        redacted(Redactor::builder(), &drawn("hunter2")),
        json!({ "password": "[REDACTED]" })
    );
}

#[test]
fn a_marker_is_told_from_a_text_that_holds_one() {
    let drawing = drawing().build().unwrap();
    let plain = Redactor::builder().marker("(gone)").build().unwrap();
    let marker = drawn("hunter2");
    for (text, of_drawing, of_plain) in [
        (marker.as_str(), true, false),
        ("[REDACTED]", true, false),
        ("(gone)", false, true),
        (format!("{marker}x").as_str(), false, false),
        (format!("x{marker}").as_str(), false, false),
        ("[REDACTED:DB]", false, false),
    ] {
        assert_eq!(drawing.is_marker(text), of_drawing, "{text}");
        assert_eq!(plain.is_marker(text), of_plain, "{text}");
    }
}

#[test]
fn a_named_value_is_written_by_its_name_and_any_other_is_drawn() {
    let redactor = drawing()
        .named_known(true)
        .known(vec![
            Secret::named("DB", "hunter2"),
            Secret::new("swordfish"),
        ])
        .build()
        .unwrap();
    assert_eq!(
        once(&redactor, "hunter2 swordfish token=abc"),
        format!(
            "[REDACTED:DB] {} token={}",
            drawn("swordfish"),
            drawn("abc")
        )
    );
}

/// Values of two names that overlap are named by neither, and drawn as they
/// are without names, however late a stream sees the second.
#[test]
fn named_values_that_overlap_are_drawn_from_the_first() {
    let values = vec![Secret::named("A", "abcd"), Secret::named("B", "cdef")];
    let naming = drawing().named_known(true).known(values);
    let after = " ".repeat(40);
    let by_bytes = naming.keys(Keys::none()).shapes(Vec::new());
    let redactor = by_bytes.build().unwrap();
    assert_eq!(
        once(&redactor, &format!("x abcdef{after}")),
        format!("x {}{after}", drawn("abcd"))
    );
    // Nor is a value named that goes on into a line too long to be read.
    let long = format!("one\ntwo{}\n", "x".repeat(60));
    let naming = drawing()
        .named_known(true)
        .known(vec![Secret::named("C", "one\ntwo")]);
    let redactor = naming.build().unwrap();
    for size in 1..=long.len() {
        let mut stream = redactor.stream().longest_line(10);
        let mut out: Vec<u8> = Vec::new();
        for piece in long.as_bytes().chunks(size) {
            out.extend(stream.push(piece));
        }
        out.extend(stream.finish());
        let written = String::from_utf8(out).unwrap();
        assert_eq!(written, format!("{}\n", drawn("one\ntwo")), "by {size}");
    }
}

#[test]
fn a_drawn_marker_is_written_so_whatever_the_marker_is() {
    let redactor = drawing().marker("(gone)").build().unwrap();
    let elsewhere = key(&[7; 32]).marker(b"hunter2");
    let text = format!("password={elsewhere} [REDACTED:~0] (gone) token=abc");
    assert_eq!(
        once(&redactor, &text),
        format!(
            "password={elsewhere} [REDACTED:~0] (gone) token={}",
            drawn("abc")
        )
    );
    // Without a key to draw with, it is a value under a key.
    let plain = Redactor::builder().build().unwrap();
    assert_eq!(
        plain.text(&format!("password={elsewhere}")),
        "password=[REDACTED]"
    );
}

#[test]
fn a_marker_is_drawn_from_the_longest_taken_where_it_starts() {
    // `x abcdef` holds back enough after it for a stream to let go of it.
    let after = " ".repeat(40);
    for (values, text, value) in [
        (["abcd", "cdef"], "abcdef", "abcd"),
        (["abc", "abcdef"], "abcdef", "abcdef"),
        (["abcdef", "abc"], "abcdef", "abcdef"),
        (["abcdef", "cd"], "abcdef", "abcdef"),
    ] {
        assert_eq!(
            once(&by_bytes(&values), &format!("x {text}{after}")),
            format!("x {}{after}", drawn(value)),
            "{values:?}"
        );
    }
}

#[test]
fn a_drawn_marker_cut_by_a_buffer_is_left() {
    // The known value is in the marker, which is a wall all the same.
    let marker = drawn("hunter2");
    let within = marker.get(12..16).unwrap();
    let text = format!("x {marker} y {within} {}", " ".repeat(40));
    let redactor = by_bytes(&[within]);
    assert_eq!(
        once(&redactor, &text),
        text.replace(&format!(" {within} "), &format!(" {} ", drawn(within)))
    );
}

#[test]
fn a_private_key_that_goes_on_past_its_line_is_written_as_the_marker() {
    let redactor = drawing().build().unwrap();
    let begins = joined("-----BEGIN RSA PRIV<>ATE KEY-----");
    let ends = joined("-----END RSA PRIV<>ATE KEY-----");
    let body = "bm90IGEgcmVhbCBrZXkgYnV0IG1hZGUgdXA=";
    let whole = format!("{begins}\\n{body}\\n{ends}");
    for text in [
        format!("{begins}\n{body}\n{ends}\n"),
        format!("private_key={begins}"),
        format!("{begins}\n"),
        begins.clone(),
    ] {
        let written = once(&redactor, &text);
        assert!(written.contains("[REDACTED]"), "{written}");
        assert!(!written.contains(DRAWN), "{written}");
    }
    // Nor is one drawn where a rule of the caller's takes as much.
    let own = || Shape::new("own", "-----BEGIN[A-Z -]+").unwrap();
    let block = || Shape::standard().unwrap();
    for shapes in [
        block().into_iter().chain([own()]).collect(),
        [own()].into_iter().chain(block()).collect::<Vec<_>>(),
    ] {
        let redactor = drawing().shapes(shapes).build().unwrap();
        assert_eq!(once(&redactor, &begins), "[REDACTED]");
    }
    // One that is whole on its line is a value like any other, and so is
    // the first of two.
    assert_eq!(once(&redactor, &whole), drawn(&whole));
    assert_eq!(
        once(&redactor, &format!("{whole} {begins}\n{body}\n")),
        format!("{} [REDACTED]", drawn(&whole))
    );
}

#[test]
fn a_line_too_long_to_read_is_written_as_the_marker() {
    let redactor = drawing().build().unwrap();
    let mut stream = redactor.stream().longest_line(12);
    let mut out = stream.push(b"password=hunter2\ntoken=abc\n");
    out.extend(stream.finish());
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!("[REDACTED]\ntoken={}\n", drawn("abc"))
    );
}

#[test]
fn a_line_left_after_the_last_reading_is_written_as_the_marker() {
    let shape = Shape::new("end", "x$").unwrap();
    let redactor = drawing()
        .keys(Keys::none())
        .shapes(vec![shape])
        .build()
        .unwrap();
    assert_eq!(
        once(&redactor, &format!("a{}", "x".repeat(9))),
        "[REDACTED]"
    );
    assert_eq!(
        once(&redactor, "axx"),
        format!("a{}{}", drawn("x"), drawn("x"))
    );
}

#[test]
fn what_is_taken_is_the_same_where_markers_are_drawn() {
    let redactor = drawing().build().unwrap();
    let text = "{\"secret\":1234} password=hunter2";
    assert_eq!(taken(&redactor, text), ["1234", "hunter2"]);
}

#[test]
fn a_redactor_that_hands_a_value_draws_the_others() {
    let redactor = drawing().build().unwrap();
    let redactor = redactor.handing(&[Secret::new("abc")]).unwrap();
    assert_eq!(
        once(&redactor, "token=abc token=hunter2"),
        format!("token=abc token={}", drawn("hunter2"))
    );
}
