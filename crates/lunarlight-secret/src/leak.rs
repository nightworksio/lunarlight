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
use crate::{Bound, EnvSecrets, Host, Secret, SecretError, SecretText, Secrets, Segment};
use lunarlight_withheld::Withholder;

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

/// Every showing of the types a secret is bound to hosts with: a secret
/// named `TOKEN` that holds `value` and is bound to a host, why it is not
/// sent to another, and a list of hosts whose entry is the value itself,
/// as a URL with a login written where a host belongs would be.
fn bound_showings(value: &str) -> Vec<(&'static str, Vec<String>)> {
    let bound = Secret::<String>::named("TOKEN", value)
        .only_to(["api.example"])
        .unwrap();
    let hosts = bound.bound().unwrap().clone();
    let host = Host::read("api.example").unwrap();
    let carried = bound.carried().unwrap();
    let misdirected = bound.misdirected(Some("evil.example"), true).unwrap();
    let unbindable = Bound::new([format!("https://user:{value}@api.example")]).unwrap_err();

    vec![
        (
            "a bound Secret<String>",
            [debugged(&bound), displayed(&bound), serialised(&bound)].concat(),
        ),
        ("Bound", debugged(&hosts)),
        ("Host", [debugged(&host), displayed(&host)].concat()),
        ("Carried", debugged(&carried)),
        (
            "Misdirected",
            [debugged(&misdirected), displayed(&misdirected)].concat(),
        ),
        (
            "BoundError",
            [
                debugged(&unbindable),
                displayed(&unbindable),
                debugged(&unbindable.reason()),
                displayed(&unbindable.reason()),
            ]
            .concat(),
        ),
    ]
}

/// Every showing of every type of the crate, each holding `value`, with the
/// name of the type it is a showing of.
fn every_showing(value: &str) -> Vec<(&'static str, Vec<String>)> {
    let named = Secret::<String>::named("TOKEN", value);
    let unnamed = Secret::<String>::new(value);
    let bytes = Secret::<Vec<u8>>::named("KEY", value.as_bytes());
    let text = SecretText::plain("Bearer ")
        .and_secret(named.clone())
        .and("&")
        .and_secret(unnamed.clone());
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

    let mut showings = bound_showings(value);
    showings.extend([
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
    ]);
    showings
}

/// The spellings a value could be printed in: itself, and its bytes as a
/// derived `Debug` or a serialiser would write a byte string.
fn spellings(value: &str) -> Vec<String> {
    let bytes = value.as_bytes();
    let decimal: Vec<String> = bytes.iter().map(ToString::to_string).collect();
    vec![
        value.to_owned(),
        decimal.join(", "),
        decimal.join(","),
        base16ct::lower::encode_string(bytes),
        base16ct::upper::encode_string(bytes),
    ]
}

#[test]
fn no_debug_display_or_serialize_of_any_type_here_prints_a_value() {
    let value = a_credential();
    let showings = every_showing(&value);
    assert_eq!(showings.len(), 14, "a type of the crate is not shown here");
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
