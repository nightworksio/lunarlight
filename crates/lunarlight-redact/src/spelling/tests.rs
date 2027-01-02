use lunarlight_encoding::percent::{self, Kept};
use lunarlight_encoding::{
    encode_base64, encode_base64_unpadded, encode_base64url, encode_base64url_padded,
};
use lunarlight_secret::Secret;
use lunarlight_testkit::exposed;

use super::{Spelling, spellings, spellings_in_either_case};
use crate::Redactor;

/// A value with every sign some carrier writes otherwise.
const VALUE: &str = "Ab/c+d=e f\"g*~\\\n\u{1}é";

#[test]
fn each_spelling_writes_the_value_as_its_carrier_does() {
    let bytes = VALUE.as_bytes();
    assert_eq!(Spelling::Written.of(VALUE), VALUE);
    assert_eq!(Spelling::Base64.of(VALUE), encode_base64(bytes));
    assert_eq!(
        Spelling::Base64Unpadded.of(VALUE),
        encode_base64_unpadded(bytes)
    );
    assert_eq!(
        Spelling::Base64Url.of(VALUE),
        encode_base64url_padded(bytes)
    );
    assert_eq!(
        Spelling::Base64UrlUnpadded.of(VALUE),
        encode_base64url(bytes)
    );
}

#[test]
fn each_spelling_has_a_name_of_its_own() {
    let names: Vec<&str> = Spelling::ALL.into_iter().map(Spelling::name).collect();
    assert_eq!(
        names,
        [
            "written",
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
        exposed(&spelled),
        ["token", "dG9rZW4=", "dG9rZW4"],
        "the Base64 of a URL is the same in two of them"
    );
    assert!(
        spelled
            .iter()
            .all(|secret| secret.name() == Some("API_KEY"))
    );
    let unnamed = spellings(&Secret::new("a b"));
    assert_eq!(
        exposed(&unnamed),
        ["a b", "YSBi"],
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
        exposed(&spellings_in_either_case(&Secret::new("aB/é"))),
        [
            "aB/é", "ab/é", "AB/é", "YUIvw6k=", "yuivw6k=", "YUIVW6K=", "YUIvw6k", "yuivw6k",
            "YUIVW6K",
        ],
        "the URL's Base64 is a spelling already given"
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

/// What the spellings leave out a redactor reads by itself: the value in a
/// URL or a form, however an encoder escaped it, and in a JSON string.
#[test]
fn a_redactor_given_the_spellings_removes_the_value_however_it_is_escaped() {
    let redactor = Redactor::builder()
        .known(spellings(&Secret::new(VALUE)))
        .build()
        .unwrap();
    let bytes = VALUE.as_bytes();
    let url = percent::encode(bytes, Kept::UNRESERVED);
    let json = serde_json::Value::from(VALUE).to_string();
    for written in [
        url.clone(),
        lower_digits(&url),
        percent::form(bytes),
        percent::encode(bytes, Kept::FORM),
        json.trim_matches('"').to_owned(),
        json.trim_matches('"').replace('/', "\\/"),
    ] {
        assert_eq!(
            redactor.text(&format!("before {written} after")),
            "before [REDACTED] after",
            "{written}"
        );
    }
}

/// `url` with the digits of each escape in lower case, as .NET writes them.
fn lower_digits(url: &str) -> String {
    let mut out = String::new();
    let mut digits = 0;
    for character in url.chars() {
        if digits > 0 {
            digits = u8::saturating_sub(digits, 1);
            out.push(character.to_ascii_lowercase());
        } else {
            digits = if character == '%' { 2 } else { 0 };
            out.push(character);
        }
    }
    out
}

#[test]
fn every_spelling_is_found_by_its_name() {
    for spelling in Spelling::ALL {
        assert_eq!(Spelling::named(spelling.name()), Some(spelling));
    }
    assert_eq!(Spelling::named("Base64"), None);
    assert_eq!(Spelling::named("url"), None);
}
