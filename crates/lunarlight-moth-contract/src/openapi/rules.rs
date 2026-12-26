//! What a document says of the rules a body is held to beside its type:
//! the kind of each, among the reasons a place may have.
//!
//! A place's `reason` is a keyword of a schema or the kind of a rule. The
//! kinds are the application's and closed, so they are an `enum` a client
//! matches on. The keywords are JSON Schema's and gain one with a dialect,
//! so any other text is a reason too: the schema is either of the two, and
//! a generator that reads an open set of words reads it as one.

use lunarlight_json::{New, Node};

use crate::valid::{ERRORS, REASON};

/// The schema of the `reason` of a place, where a body is held to rules of
/// the kinds `rules`: a string, and where there are any, one of them or any
/// other.
pub(super) fn reason(rules: &[String]) -> New<'_> {
    let string = New::Object(vec![("type", New::String("string"))]);
    if rules.is_empty() {
        return string;
    }
    let named = rules.iter().map(|kind| New::String(kind)).collect();
    let named = New::Object(vec![("enum", New::Array(named))]);
    New::Object(vec![("anyOf", New::Array(vec![named, string]))])
}

/// The kind of each rule that `members`, those of a problem that names
/// each place a body is off, says a place may be named for: none where its
/// `reason` is any text.
pub(crate) fn ruled_by(members: Node<'_>) -> Vec<Node<'_>> {
    let named = [ERRORS, "items", "properties", REASON, "anyOf"]
        .into_iter()
        .try_fold(members, |node, key| node.get(key.into()))
        .and_then(|either| either.children().find_map(|one| one.get("enum".into())));
    named.map_or_else(Vec::new, |named| named.children().collect())
}

#[cfg(test)]
mod tests;
