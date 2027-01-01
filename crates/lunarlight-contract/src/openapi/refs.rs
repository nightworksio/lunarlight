//! The places the types of an operation are named at in its document.

use std::collections::{BTreeMap, BTreeSet};

use lunarlight_json::Pointer;

use super::{COMPONENTS, UNPROCESSABLE};
use crate::operation::{Operation, Success};
use crate::{keyed, retirement};

/// The places a type is named in an operation's document, written once
/// for the operation's tree to borrow.
pub(super) struct Refs<'a> {
    pub(super) body: Option<String>,
    /// Each status of success, the place of the type answered on it, and
    /// how it is answered.
    pub(super) successes: Vec<(String, Option<String>, &'a Success)>,
    /// Each status of an error the document names, with the problems it is
    /// one of, and the place of the type of the answer it declines with.
    pub(super) refused: Vec<(String, Option<Refused<'a>>, Option<String>)>,
    /// What says when the operation goes, where it is going.
    pub(super) retirement: Option<Vec<(&'static str, String)>>,
}

/// The problems an operation answers with on one status.
#[derive(Default)]
pub(super) struct Refused<'a> {
    /// The code of each it names.
    pub(super) codes: Vec<&'a str>,
    /// The kind of each it is refused with for its key.
    pub(super) kinds: &'static [&'static str],
}

/// The places `operation`'s types are named at in the document.
pub(super) fn refs(operation: &Operation) -> Refs<'_> {
    let mut problems: BTreeMap<u16, Vec<&str>> = BTreeMap::new();
    for refusal in &operation.refusals {
        problems
            .entry(refusal.status)
            .or_default()
            .push(&refusal.code);
    }
    // The answer to a checked body, and to a key that is refused, is one
    // response with the problems the operation names on its status, and one
    // of no code where it names none there.
    let checked = operation.checked.then_some(UNPROCESSABLE);
    for status in checked.into_iter().chain(keyed::statuses(operation.keyed)) {
        problems.entry(status).or_default();
    }
    let mut declined: BTreeMap<u16, String> = operation
        .declined
        .iter()
        .map(|declined| (declined.status, place(&declined.answer)))
        .collect();
    let statuses: BTreeSet<u16> = problems.keys().chain(declined.keys()).copied().collect();
    let refused = statuses
        .into_iter()
        .map(|status| {
            let kinds = keyed::kinds(operation.keyed, status);
            let problem = problems.remove(&status);
            let problem = problem.map(|codes| Refused { codes, kinds });
            (status.to_string(), problem, declined.remove(&status))
        })
        .collect();
    Refs {
        refused,
        retirement: operation.retirement().map(retirement::members),
        body: operation.body.as_deref().map(place),
        successes: operation
            .successes
            .iter()
            .map(|success| {
                (
                    success.status.to_string(),
                    success.answer.as_deref().map(place),
                    success,
                )
            })
            .collect(),
    }
}

/// The place of the type `name` in the document: its component, by its
/// name as a pointer writes a token, a `/` in it as `~1` and a `~` as `~0`.
pub(super) fn place(name: &str) -> String {
    let token = Pointer::root().child(name);
    format!("{}{token}", COMPONENTS.trim_end_matches('/'))
}

/// The type the place `place` in the document names: the name of a
/// component, read as a pointer's token.
pub(super) fn component(place: &str) -> Option<String> {
    let token = place.strip_prefix(COMPONENTS)?;
    let pointer = Pointer::parse(&format!("/{token}")).ok()?;
    let mut tokens = pointer.tokens();
    let name = tokens.next()?.to_owned();
    tokens.next().is_none().then_some(name)
}
