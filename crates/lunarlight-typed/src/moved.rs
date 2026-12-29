//! A schema written again with its references made to name the same types
//! at another place.

use std::collections::BTreeMap;

use lunarlight_json::{New, Node, Value};

use crate::keyword::identifiers;

/// What each `$ref` of the schema `node` names, by where it starts, as `to`
/// says it: one `to` says nothing of is left out. A value the schema holds as
/// data, an example or a default, is no reference.
pub fn moved(node: Node<'_>, to: impl Fn(&str) -> Option<String>) -> BTreeMap<usize, String> {
    identifiers(node)
        .into_iter()
        .filter(|node| node.name() == "$ref")
        .filter_map(|node| Some((node.span().start, to(node.as_str()?)?)))
        .collect()
}

/// `node` as a value to write, each string that starts where `moved` holds
/// one written as `moved` says.
///
/// The value was read within the limits of a document's depth, so the
/// calls are as deep as the limits let a document be.
#[must_use]
pub fn tree<'a>(node: Node<'a>, moved: &'a BTreeMap<usize, String>) -> New<'a> {
    match node.value() {
        Value::Null => New::Null,
        Value::Bool(value) => New::Bool(value),
        // Read from the document, so written as JSON already.
        Value::Number(written) => New::Raw(written),
        Value::String(text) => {
            New::String(moved.get(&node.span().start).map_or(text, String::as_str))
        }
        Value::Array(array) => New::Array(array.items().map(|item| tree(item, moved)).collect()),
        Value::Object(object) => New::Object(
            object
                .members()
                .map(|member| (member.name(), tree(member, moved)))
                .collect(),
        ),
    }
}
