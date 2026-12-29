//! That a failure an engine refused with explains itself as the engine
//! explains its own error, and one of the surface's own as nothing.
#![cfg(all(
    feature = "explain",
    feature = "cassette",
    feature = "messageformat",
    feature = "statement",
    feature = "trace",
    feature = "webhook-sign"
))]

use lunarlight_bridge::{
    Failure, cassette, locale, messageformat, redact, statement, trace, webhook,
};
use lunarlight_problem::Explain;

lunarlight_problem::codes! {
    index: "https://acme.example/errors",
    REFUSED = "ACME-1" { status: 422, title: "Refused", docs: "Read what was refused." }
}

/// What `answered` fails with, explained: what happened, and the detail.
/// None where it was answered, or where the failure carries no error.
fn explained<T>(answered: Result<T, Failure>) -> Option<(String, Option<String>)> {
    let problem = answered.err()?.explained?.explain(REFUSED);
    assert_eq!(problem.code(), REFUSED);
    Some((
        problem.what().to_owned(),
        problem.detail().map(str::to_owned),
    ))
}

/// The failure a host makes itself, as though the engine had answered it,
/// or the surface's own where the engine has no refusal of that name.
fn made(failure: Result<Failure, Failure>) -> Result<(), Failure> {
    failure.and_then(Err)
}

#[test]
fn an_engines_failure_is_explained_as_the_engine_explains_it() {
    let failures = [
        (
            explained(cassette::Cassette::read("[", "{}")),
            "The cassette could not be read.",
        ),
        (
            explained(messageformat::Message::parse("{$x", "mf2")),
            "Something is wrong with the message.",
        ),
        (
            explained(messageformat::PluralForms::parse("nplurals=")),
            "The Plural-Forms header of the catalog cannot be read.",
        ),
        (
            explained(
                messageformat::PluralForms::parse("nplurals=2; plural=1/n;")
                    .and_then(|forms| forms.evaluate("0")),
            ),
            "The Plural-Forms expression has no value for a count.",
        ),
        (
            explained(trace::traceparent("00")),
            "A traceparent could not be read.",
        ),
        (
            explained(trace::tracestate("[\"=\"]")),
            "A tracestate could not be read.",
        ),
        (
            explained(made(redact::refused("known", "{}"))),
            "The known values are too many or too long to be looked for at once.",
        ),
        (
            explained(made(redact::refused("too_many", "{}"))),
            "The value holds more values than a redactor reads.",
        ),
    ];
    for (explained, said) in failures {
        let (what, detail) = explained.expect(said);
        assert_eq!(what, said);
        assert!(detail.is_some(), "{said}");
    }
    // A leak says neither which secret nor where, so it has no detail.
    let leak = explained(made(redact::refused("leak", "{}")));
    assert_eq!(
        leak,
        Some(("The text still holds a known secret.".to_owned(), None))
    );
}

#[test]
fn each_other_engine_explains_its_own_too() {
    let failures = [
        explained(statement::read_statements(b"", r#"{"year":2026}"#)),
        explained(made(locale::refused("too_long", "{}"))),
        explained(made(webhook::refused("wrong_signature", "{}"))),
        explained(made(webhook::refused_to_sign("no_id"))),
    ];
    for explained in failures {
        let (what, detail) = explained.expect("the engine explains its error");
        assert_ne!(what, "");
        assert!(detail.is_some(), "{what}");
    }
}

#[test]
fn a_failure_of_the_surface_has_no_explanation() {
    let unread = locale::refused("no_such_kind", "{}").expect_err("the engine has none");
    assert_eq!(unread.kind, Failure::REQUEST);
    assert!(unread.explained.is_none());
}

#[test]
fn a_kept_error_shows_no_more_than_that_it_is_kept() {
    let refused = trace::traceparent("00").expect_err("the engine refuses it");
    assert_eq!(format!("{:?}", refused.explained), "Some(Explained)");
}
