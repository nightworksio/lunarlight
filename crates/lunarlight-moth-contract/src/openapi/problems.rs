//! The problems a document says an operation answers with, each a response
//! of `application/problem+json`.

use lunarlight_json::New;

use super::rules::{open, reason};
use super::{CODE, Refused, content};
use crate::keyed::KIND;
use crate::media::PROBLEM;
use crate::valid::{ERRORS, ERRORS_CUT, POINTER, REASON};

/// A schema of the type `name` alone.
fn of_type<'a>(name: &'static str) -> New<'a> {
    New::Object(vec![("type", New::String(name))])
}

/// The members of a problem, as RFC 9457 writes them, and `code` and
/// `kind`, each where `refused` names any of it.
fn problem_members<'a>(refused: &Refused<'a>) -> Vec<(&'static str, New<'a>)> {
    let mut members = vec![
        ("type", of_type("string")),
        ("title", of_type("string")),
        ("status", of_type("integer")),
        ("detail", of_type("string")),
        ("instance", of_type("string")),
    ];
    if !refused.codes.is_empty() {
        let named = refused.codes.iter().copied().map(New::String).collect();
        members.push((CODE, New::Object(vec![("enum", New::Array(named))])));
    }
    if !refused.kinds.is_empty() {
        members.push((KIND, open(refused.kinds.iter().copied())));
    }
    members
}

/// A response of `description`, a problem of the members `members`, of
/// which `required` are always there.
fn problem_of<'a>(
    description: &'static str,
    members: Vec<(&'static str, New<'a>)>,
    required: &[&'static str],
) -> New<'a> {
    let mut schema = vec![
        ("type", New::String("object")),
        ("properties", New::Object(members)),
    ];
    if !required.is_empty() {
        let required = required.iter().copied().map(New::String);
        schema.push(("required", New::Array(required.collect())));
    }
    New::Object(vec![
        ("description", New::String(description)),
        ("content", content(PROBLEM, New::Object(schema))),
    ])
}

/// The answer to an error: a problem, as RFC 9457 writes its members, of
/// one of the codes of `refused` where it names any, in its member `code`,
/// and of one of its kinds or any other, in its member `kind`.
pub(super) fn problem<'a>(refused: &Refused<'a>) -> New<'a> {
    problem_of(
        "A problem, as RFC 9457 writes one.",
        problem_members(refused),
        &[],
    )
}

/// The answer to a body that is off its type: a problem that names each
/// place it is off, as [`Valid`](crate::Valid) answers one. `errors` holds
/// each place, the JSON Pointer of it in the body and the keyword of the
/// type's schema it does not meet or the kind of the rule of `ruled` it
/// breaks, and `errors_cut` whether there are more places than it holds.
/// Both are always there, but where the status is one of a problem of
/// `refused` too, which holds neither.
pub(super) fn invalid<'a>(refused: &Refused<'a>, ruled: &'a [String]) -> New<'a> {
    let place = New::Object(vec![
        ("type", New::String("object")),
        (
            "properties",
            New::Object(vec![(POINTER, of_type("string")), (REASON, reason(ruled))]),
        ),
        (
            "required",
            New::Array(vec![New::String(POINTER), New::String(REASON)]),
        ),
    ]);
    let mut members = problem_members(refused);
    members.push((
        ERRORS,
        New::Object(vec![("type", New::String("array")), ("items", place)]),
    ));
    members.push((ERRORS_CUT, of_type("boolean")));
    let required: &[&'static str] = if refused.codes.is_empty() && refused.kinds.is_empty() {
        &[ERRORS, ERRORS_CUT]
    } else {
        &[]
    };
    let description = if ruled.is_empty() {
        "The body is off its type: a problem that names each place it is."
    } else {
        "The body is off its type or breaks a rule: a problem that names each place it does."
    };
    problem_of(description, members, required)
}
