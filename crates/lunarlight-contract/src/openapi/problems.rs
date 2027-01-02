//! The problems a document says an operation answers with, each a response
//! of `application/problem+json`, written and read back.

use lunarlight_json::{New, Node, Value};

use super::rules::{open, reason};
use super::{CODE, Refused, content, unread};
use crate::error::Error;
use crate::keyed::KIND;
use crate::media::{JSON, PROBLEM};
use crate::members::{ERRORS, ERRORS_CUT, POINTER, REASON};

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
/// place it is off, by the members [`ERRORS`] and [`ERRORS_CUT`] name. `errors` holds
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

/// The answer an operation declines a request with, JSON of `schema`, or
/// `problem`, where one is answered on its status too: one response of both.
pub(super) fn or_answer<'a>(schema: New<'a>, problem: Option<New<'a>>) -> New<'a> {
    let mut description = "The answer.";
    let mut media = vec![(JSON, New::Object(vec![("schema", schema)]))];
    if let Some(New::Object(members)) = problem {
        description = "The answer, or a problem, as RFC 9457 writes one.";
        for (name, member) in members {
            if let ("content", New::Object(problem)) = (name, member) {
                media.extend(problem);
            }
        }
    }
    New::Object(vec![
        ("description", New::String(description)),
        ("content", New::Object(media)),
    ])
}

/// The members of the problem `response` answers with, where it is one.
pub(super) fn members(response: Node<'_>) -> Option<Node<'_>> {
    response
        .get("content".into())
        .and_then(|content| content.get(PROBLEM.into()))
        .and_then(|media| media.get("schema".into()))
        .and_then(|schema| schema.get("properties".into()))
}

/// Whether `response` is the answer to a body that is off its type, as
/// this crate writes it: a problem with the member that holds each place.
pub(super) fn checks(response: Node<'_>) -> bool {
    members(response).is_some_and(|members| members.get(ERRORS.into()).is_some())
}

/// The codes the problem `response` answers with is one of, where its
/// member `code` names any.
pub(super) fn coded(response: Node<'_>) -> Option<Node<'_>> {
    members(response)
        .and_then(|members| members.get(CODE.into()))
        .and_then(|code| code.get("enum".into()))
}

/// The status of an error `key` of a response names, `4xx` or `5xx`.
pub(super) fn error(key: &str) -> Option<u16> {
    key.parse::<u16>()
        .ok()
        .filter(|status| (400..=599).contains(status))
}

/// The code of each problem `response` answers with, as its member `code`
/// names them; a response of anything else is not as a document is
/// written.
pub(super) fn codes(response: Node<'_>) -> Result<Vec<&str>, Error> {
    let codes = coded(response).ok_or_else(|| unread(response))?;
    let Value::Array(array) = codes.value() else {
        return Err(unread(codes));
    };
    let named: Vec<&str> = array.items().filter_map(|code| code.as_str()).collect();
    if named.is_empty() || named.len() != array.items().count() {
        return Err(unread(codes));
    }
    Ok(named)
}
