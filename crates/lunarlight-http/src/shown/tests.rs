use lunarlight_secret::Segment;

use super::*;
use crate::Headers;
use crate::testing::a_credential;

/// The names of `shown`, in their order.
fn names(shown: &ShownHeaders) -> Vec<&str> {
    shown.names().collect()
}

#[test]
fn a_header_added_stands_once_after_those_there_are_in_small_letters() {
    let shown = ShownHeaders::NONE.with("X-Served-By").unwrap();
    let shown = shown.with("server").unwrap();
    let again = shown.clone().with("x-served-BY").unwrap();
    assert_eq!(names(&shown), ["x-served-by", "server"]);
    assert_eq!(again, shown);
    assert_eq!(names(&shown.without("X-SERVED-by").unwrap()), ["server"]);
    assert_eq!(names(&ShownHeaders::NONE), Vec::<&str>::new());
}

#[test]
fn the_standard_ones_are_shown_where_nobody_says_which() {
    let standard = ShownHeaders::default();
    assert_eq!(standard, ShownHeaders::STANDARD);
    assert!(standard.shows("Accept-LANGUAGE"));
    assert!(!standard.shows("X-Served-By"));
    assert!(!ShownHeaders::NONE.shows("Date"));
    assert!(names(&standard).is_sorted(), "{standard:?}");
}

#[test]
fn a_name_that_is_refused_says_why_and_not_which() {
    let refused = |name: &str| ShownHeaders::STANDARD.with(name).unwrap_err();
    assert_eq!(refused("X Served"), ShownHeadersError::Name);
    assert_eq!(refused("Cookie"), ShownHeadersError::Credential);
    let untaken = ShownHeaders::STANDARD.without("Date:").unwrap_err();
    assert_eq!((untaken, untaken.kind()), (ShownHeadersError::Name, "name"));
    assert_eq!(
        untaken.to_string(),
        "a header that is shown is named by a token of RFC 9110"
    );
    assert_eq!(
        refused("X-Acme-Token").to_string(),
        "a header that carries a credential by its name is never shown"
    );
}

#[test]
fn a_value_that_reads_as_a_credential_is_a_secret_as_it_is_held() {
    // Not only where the headers are printed: a value taken out of them
    // shows itself.
    let given = format!("Bearer {}", a_credential());
    let headers = Headers::received([("Accept", given.as_str()), ("Accept", "text/html")]);
    let held: Vec<String> = headers.all("accept").map(ToString::to_string).collect();
    assert_eq!(held, ["[REDACTED]", "text/html"]);
    let whole = headers
        .get("accept")
        .map(|value| value.expose().to_string());
    assert_eq!(whole, Some(given));
}

#[test]
fn a_key_among_words_is_held_as_the_one_secret_of_its_value() {
    let digits = "0123456789abcdef".repeat(2);
    let written = format!("text/html, {digits};q=1");
    let held = held(written.clone());
    assert_eq!(held.expose().as_str(), written);
    assert_eq!(held.to_string(), "text/html, [REDACTED];q=1");
    let secrets: Vec<&str> = held
        .secrets()
        .map(|secret| secret.expose().as_str())
        .collect();
    assert_eq!(secrets, [digits]);
    // A value with no key in it is one plain text.
    let plain = super::held("text/html, */*".to_owned());
    assert_eq!(
        plain.segments(),
        [Segment::Plain("text/html, */*".to_owned())]
    );
}

#[test]
fn what_parts_a_key_from_its_neighbours_is_no_part_of_it() {
    let digits = "0123456789abcdef".repeat(2);
    for sign in [
        " ", "\t", ",", ";", "=", "/", "\"", "(", ")", "<", ">", "@", "?", "#",
    ] {
        let held = held(format!("chat{sign}{digits}{sign}chat"));
        assert_eq!(
            held.to_string(),
            format!("chat{sign}[REDACTED]{sign}chat"),
            "{sign:?}"
        );
    }
}
