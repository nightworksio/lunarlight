//! Nothing in this crate prints a value.
//!
//! Every type the crate has is made here holding the same value, and shown
//! every way it can be: `Debug`, plain and pretty, `Display` where it has
//! one, and `Serialize` where it has one. The value is in none of them. A
//! type added to the crate is added to [`every_showing`], and the count in
//! the test below is what makes a forgotten one a failing test rather than
//! a silent one.

use std::fmt::{Debug, Display};

use serde::Serialize;

use crate::testing::{a_credential, now};
use crate::withheld::Withholder;
use crate::{EnvSecrets, Secret, SecretError, SecretText, Secrets, Segment};

fn debugged(value: &impl Debug) -> Vec<String> {
    vec![format!("{value:?}"), format!("{value:#?}")]
}

fn displayed(value: &impl Display) -> Vec<String> {
    vec![format!("{value}"), format!("{value:#}"), value.to_string()]
}

fn serialised(value: &impl Serialize) -> Vec<String> {
    vec![
        serde_json::to_string(value).unwrap(),
        serde_json::to_string_pretty(value).unwrap(),
        serde_json::to_value(value).unwrap().to_string(),
    ]
}

/// A type that holds the crate's types and derives what an application
/// would, which is how a value reaches a log in the first place.
#[derive(Debug, Serialize)]
struct Derived {
    one: Secret<String>,
    bytes: Secret<Vec<u8>>,
    text: SecretText,
    several: Vec<Secret<String>>,
    maybe: Option<SecretText>,
}

/// Every showing of every type of the crate, each holding `value`, with the
/// name of the type it is a showing of.
fn every_showing(value: &str) -> Vec<(&'static str, Vec<String>)> {
    let named = Secret::<String>::named("TOKEN", value);
    let unnamed = Secret::<String>::new(value);
    let bytes = Secret::<Vec<u8>>::named("KEY", value.as_bytes());
    let text = SecretText::plain("Bearer ")
        .then_secret(named.clone())
        .then("&")
        .then_secret(unnamed.clone());
    let segment = Segment::Secret(named.clone());
    let environment = EnvSecrets::from_vars([
        ("TOKEN".to_owned(), value.to_owned()),
        ("TOKEN_FILE".to_owned(), "/nowhere/token".to_owned()),
        ("ABSENT_FILE".to_owned(), "/nowhere/absent".to_owned()),
    ])
    .with_directory_variable("SECRETS_DIR");
    let clashing = now(environment.get("TOKEN")).unwrap_err();
    let unreadable = now(environment.get("ABSENT")).unwrap_err();
    let missing = now(environment.get("OTHER")).unwrap_err();
    let read: Result<Secret<String>, SecretError> =
        now(EnvSecrets::from_vars([("TOKEN".to_owned(), value.to_owned())]).get("TOKEN"));
    let derived = Derived {
        one: named.clone(),
        bytes: bytes.clone(),
        text: text.clone(),
        several: vec![named.clone(), unnamed.clone()],
        maybe: Some(text.clone()),
    };
    let withholder = Withholder::default();

    vec![
        (
            "Secret<String>",
            [
                debugged(&named),
                displayed(&named),
                serialised(&named),
                debugged(&unnamed),
                displayed(&unnamed),
                serialised(&unnamed),
                vec![named.redacted(), unnamed.redacted()],
            ]
            .concat(),
        ),
        (
            "Secret<Vec<u8>>",
            [
                debugged(&bytes),
                displayed(&bytes),
                serialised(&bytes),
                vec![bytes.redacted()],
            ]
            .concat(),
        ),
        (
            "SecretText",
            [
                debugged(&text),
                displayed(&text),
                serialised(&text),
                vec![text.redacted()],
            ]
            .concat(),
        ),
        ("Segment", debugged(&segment)),
        ("EnvSecrets", debugged(&environment)),
        (
            "SecretError",
            [
                debugged(&clashing),
                displayed(&clashing),
                debugged(&unreadable),
                displayed(&unreadable),
                debugged(&missing),
                displayed(&missing),
                debugged(&read),
            ]
            .concat(),
        ),
        (
            "Withholder",
            [
                debugged(&withholder),
                vec![withholder.withheld(&format!("token={value}"))],
            ]
            .concat(),
        ),
        (
            "a type deriving over them",
            [debugged(&derived), serialised(&derived)].concat(),
        ),
    ]
}

/// The spellings a value could be printed in: itself, and its bytes as a
/// derived `Debug` or a serialiser would write a byte string.
fn spellings(value: &str) -> Vec<String> {
    let bytes = value.as_bytes();
    let decimal: Vec<String> = bytes.iter().map(ToString::to_string).collect();
    let hex = bytes
        .iter()
        .fold(String::new(), |hex, byte| format!("{hex}{byte:02x}"));
    vec![
        value.to_owned(),
        decimal.join(", "),
        decimal.join(","),
        hex.clone(),
        hex.to_uppercase(),
    ]
}

#[test]
fn no_debug_display_or_serialize_of_any_type_here_prints_a_value() {
    let value = a_credential();
    let showings = every_showing(&value);
    assert_eq!(showings.len(), 8, "a type of the crate is not shown here");
    for (kind, shown) in showings {
        assert!(!shown.is_empty(), "{kind} is shown no way at all");
        for showing in shown {
            assert!(!showing.is_empty(), "{kind} was shown as nothing");
            for spelling in spellings(&value) {
                assert!(
                    !showing.contains(&spelling),
                    "{kind} printed its value: {showing}"
                );
            }
        }
    }
}

#[test]
fn the_check_would_see_a_value_that_was_printed() {
    // What the test above looks for is what a leak looks like: the same
    // value shown by the types a secret is held in to keep it from this.
    let value = a_credential();
    let leaks = [
        format!("{value:?}"),
        format!("{:?}", value.as_bytes()),
        serde_json::to_string(value.as_bytes()).unwrap(),
        serde_json::to_string(&value).unwrap(),
    ];
    for leak in leaks {
        assert!(
            spellings(&value)
                .iter()
                .any(|spelling| leak.contains(spelling)),
            "{leak}"
        );
    }
    // And the value is really held by what was shown.
    let named = Secret::<String>::named("TOKEN", value.clone());
    assert_eq!(*named.expose(), value);
    assert_eq!(
        *SecretText::secret(named).expose(),
        value,
        "the text holds the value it does not show"
    );
}
