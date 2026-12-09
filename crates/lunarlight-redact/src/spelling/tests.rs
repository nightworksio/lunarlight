use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use lunarlight_secret::Secret;

use super::{Spelling, spellings, spellings_in_either_case};
use crate::Redactor;

/// A value with every sign some spelling writes otherwise.
const VALUE: &str = "Ab/c+d=e f\"g*~\\\n\u{1}é";

fn texts(secrets: &[Secret<String>]) -> Vec<String> {
    secrets
        .iter()
        .map(|secret| secret.expose().clone())
        .collect()
}

#[test]
fn each_spelling_writes_the_value_as_its_carrier_does() {
    let bytes = VALUE.as_bytes();
    assert_eq!(Spelling::Written.of(VALUE), VALUE);
    assert_eq!(
        Spelling::Url.of(VALUE),
        "Ab%2Fc%2Bd%3De%20f%22g%2A~%5C%0A%01%C3%A9"
    );
    assert_eq!(
        Spelling::Form.of(VALUE),
        "Ab%2Fc%2Bd%3De+f%22g*%7E%5C%0A%01%C3%A9"
    );
    assert_eq!(
        Spelling::FormSpaced.of(VALUE),
        "Ab%2Fc%2Bd%3De%20f%22g*%7E%5C%0A%01%C3%A9"
    );
    assert_eq!(Spelling::Json.of(VALUE), "Ab/c+d=e f\\\"g*~\\\\\\n\\u0001é");
    assert_eq!(Spelling::Base64.of(VALUE), STANDARD.encode(bytes));
    assert_eq!(
        Spelling::Base64Unpadded.of(VALUE),
        STANDARD_NO_PAD.encode(bytes)
    );
    assert_eq!(Spelling::Base64Url.of(VALUE), URL_SAFE.encode(bytes));
    assert_eq!(
        Spelling::Base64UrlUnpadded.of(VALUE),
        URL_SAFE_NO_PAD.encode(bytes)
    );
    assert_eq!(Spelling::Url.of("-._~az09AZ"), "-._~az09AZ");
    assert_eq!(Spelling::Form.of("  -._*"), "++-._*");
    assert_eq!(Spelling::FormSpaced.of("  -._*~"), "%20%20-._*%7E");
}

#[test]
fn each_spelling_has_a_name_of_its_own() {
    let names: Vec<&str> = Spelling::ALL.into_iter().map(Spelling::name).collect();
    assert_eq!(
        names,
        [
            "written",
            "url",
            "form",
            "form_spaced",
            "json",
            "base64",
            "base64_unpadded",
            "base64url",
            "base64url_unpadded"
        ]
    );
}

#[test]
fn a_value_is_spelled_every_way_once_each_and_keeps_its_name() {
    let spelled = spellings(&Secret::named("API_KEY", "token"));
    assert_eq!(
        texts(&spelled),
        ["token", "dG9rZW4=", "dG9rZW4"],
        "a value with no sign to escape is the same in four of them"
    );
    assert!(
        spelled
            .iter()
            .all(|secret| secret.name() == Some("API_KEY"))
    );
    let unnamed = spellings(&Secret::new("a b"));
    assert_eq!(
        texts(&unnamed),
        ["a b", "a%20b", "a+b", "YSBi"],
        "the padded and unpadded Base64 of three bytes are one text"
    );
    assert!(unnamed.iter().all(|secret| secret.name().is_none()));
}

#[test]
fn a_blank_value_has_no_spellings() {
    assert_eq!(spellings(&Secret::new(" \t\n")), []);
    assert_eq!(spellings(&Secret::new("")), []);
    assert_eq!(spellings_in_either_case(&Secret::new(" ")), []);
}

#[test]
fn either_case_follows_each_spelling_with_its_lower_and_upper_case() {
    assert_eq!(
        texts(&spellings_in_either_case(&Secret::new("aB/é"))),
        [
            "aB/é",
            "ab/é",
            "AB/é",
            "aB%2F%C3%A9",
            "ab%2f%c3%a9",
            "AB%2F%C3%A9",
            "YUIvw6k=",
            "yuivw6k=",
            "YUIVW6K=",
            "YUIvw6k",
            "yuivw6k",
            "YUIVW6K",
        ],
        "the form, the JSON and the URL's Base64 are spellings already given"
    );
}

#[test]
fn a_redactor_given_the_spellings_removes_the_value_in_each() {
    let redactor = Redactor::builder()
        .known(spellings(&Secret::new(VALUE)))
        .build()
        .unwrap();
    for spelling in Spelling::ALL {
        let written = spelling.of(VALUE);
        assert_eq!(
            redactor.text(&format!("before {written} after")),
            "before [REDACTED] after",
            "{}",
            spelling.name()
        );
    }
}

#[test]
fn a_url_and_a_form_escape_in_upper_case_and_keep_what_each_keeps() {
    assert_eq!(Spelling::Url.of("a~*\u{1f} é"), "a~%2A%1F%20%C3%A9");
    assert_eq!(Spelling::FormSpaced.of("a~*\u{1f} é"), "a%7E*%1F%20%C3%A9");
    assert_eq!(Spelling::Form.of("a~*\u{1f} é"), "a%7E*%1F+%C3%A9");
}

#[test]
fn every_spelling_is_found_by_its_name() {
    for spelling in Spelling::ALL {
        assert_eq!(Spelling::named(spelling.name()), Some(spelling));
    }
    assert_eq!(Spelling::named("Base64"), None);
}
