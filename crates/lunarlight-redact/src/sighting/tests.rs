use lunarlight_secret::Secret;

use super::*;
use crate::testing::known;
use crate::{Keys, Redactor, Shape};

/// Each secret found in `text`, as its rule, its byte and its line.
fn seen(redactor: &Redactor, text: &str) -> Vec<(String, usize, usize)> {
    let scanned = redactor.scan(text).into_iter();
    scanned
        .map(|found| {
            let place = found.place();
            (found.rule().to_owned(), place.offset(), place.line())
        })
        .collect()
}

fn at(rule: &str, offset: usize, line: usize) -> (String, usize, usize) {
    (rule.to_owned(), offset, line)
}

#[test]
fn a_scan_says_which_rule_found_a_secret_and_where() {
    let redactor = Redactor::builder()
        .shapes(vec![Shape::new("acme", "acme_[a-z]{8}").unwrap()])
        .known(vec![
            Secret::named("SMTP_PASSWORD", "hunter2"),
            Secret::new("swordfish"),
        ])
        .build()
        .unwrap();
    // Bytes, and lines as an editor counts them: `\r\n` is one end.
    let text = "\u{e9} hunter2\r\n?token=abc&x=1\racme_abcdefgh [REDACTED]\nswordfish";
    assert_eq!(
        seen(&redactor, text),
        [
            at("known:SMTP_PASSWORD", 3, 1),
            at("key:token", 19, 2),
            at("shape:acme", 27, 3),
            at("known", 52, 4),
        ]
    );
    assert_eq!(
        redactor.scan("an ordinary line [REDACTED]"),
        Vec::<Sighting>::new()
    );
}

#[test]
fn a_secret_is_of_the_rule_its_marker_counts_for() {
    let redactor = Redactor::builder()
        .known(known(&["hunter2"]))
        .build()
        .unwrap();
    assert_eq!(seen(&redactor, "password=hunter2"), [at("known", 9, 1)]);
    assert_eq!(
        seen(&redactor, "password=xhunter2"),
        [at("key:password", 9, 1)]
    );
}

#[test]
fn what_a_later_reading_finds_is_placed_in_the_text_as_it_was_given() {
    let redactor = Redactor::builder()
        .keys(Keys::none())
        .shapes(vec![Shape::new("end", "x$").unwrap()])
        .build()
        .unwrap();
    assert_eq!(
        seen(&redactor, "ok\naxx\nok"),
        [at("shape:end", 4, 2), at("shape:end", 5, 2)]
    );
}

#[test]
fn a_sighting_shows_nothing_of_the_secret() {
    let redactor = Redactor::builder().build().unwrap();
    let shown = format!("{:?}", redactor.scan("password=hunter2"));
    assert_eq!(
        shown,
        r#"[Sighting { rule: "key:password", place: Place { offset: 9, line: 1 } }]"#
    );
}
