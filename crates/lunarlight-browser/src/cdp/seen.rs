//! What a page is to a person who does not see it: the elements the browser
//! hands to a screen reader, each with its role, its name and its states.
//!
//! The browser works these out from the page, its style and ARIA together,
//! so they say what an attribute came to and not only that it is there.
//! What a screen reader makes of them is its own.

use lunarlight_json::{New, Node, Value};

use super::command;
use crate::error::{Error, Reason};
use crate::frame::{Frame, object, string};

/// The command that asks for every element of the page in the tab attached
/// as `session`, as the browser exposes it. [`exposed`] reads the reply.
#[must_use]
pub fn tree(id: u64, session: Option<&str>) -> Frame {
    command(
        id,
        session,
        "Accessibility.getFullAXTree",
        New::Object(vec![]),
    )
}

/// An element as it is exposed. A text that it has not is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exposed {
    /// What it is, by ARIA's word for it, or by the browser's own for what
    /// ARIA has none for.
    pub role: String,
    /// What it is called.
    pub name: String,
    /// What is said of it beside its name.
    pub description: String,
    /// What it holds, as a field does.
    pub value: String,
    /// Its states and properties in the browser's order, each a name and
    /// what it is: `selected` and `true`, `orientation` and `vertical`. One
    /// that only points at other elements is left out, and so is one that
    /// is named again.
    pub states: Vec<(String, String)>,
}

impl Exposed {
    /// What the state `name` is, where the element has it.
    #[must_use]
    pub fn state(&self, name: &str) -> Option<&str> {
        let mut states = self.states.iter();
        states
            .find(|(state, _)| state == name)
            .map(|(_, value)| value.as_str())
    }
}

/// What the member `key` of `node` is, a value the browser wrapped in an
/// object that says its type, where it is a text, a number or a truth.
fn said(node: &Node<'_>, key: &str) -> Option<String> {
    match object(node, key)?.get("value".into())?.value() {
        Value::String(text) => Some(text.to_owned()),
        Value::Number(written) => Some(written.to_owned()),
        Value::Bool(truth) => Some(truth.to_string()),
        _ => None,
    }
}

/// The items of the array that is the member `key` of `node`.
fn items<'a>(node: &Node<'a>, key: &str) -> Option<impl Iterator<Item = Node<'a>> + use<'a>> {
    match node.get(key.into())?.value() {
        Value::Array(array) => Some(array.items()),
        _ => None,
    }
}

/// The elements in `result`, the result of the reply to [`tree`]'s command,
/// in the browser's order, but for those it hands to nobody.
///
/// # Errors
///
/// [`Reason::Malformed`] where the result has no `nodes` that are an array,
/// or one of them does not say whether it is ignored.
pub fn exposed(result: &Node<'_>) -> Result<Vec<Exposed>, Error> {
    let malformed = |node: &Node<'_>| Error::new(Reason::Malformed).at(node.span().start);
    let mut all = Vec::new();
    for node in items(result, "nodes").ok_or_else(|| malformed(result))? {
        let said_ignored = node.get("ignored".into()).map(|ignored| ignored.value());
        let Some(Value::Bool(ignored)) = said_ignored else {
            return Err(malformed(&node));
        };
        if ignored {
            continue;
        }
        let text = |key: &str| said(&node, key).unwrap_or_default();
        let mut states: Vec<(String, String)> = Vec::new();
        for state in items(&node, "properties").into_iter().flatten() {
            if let (Some(name), Some(value)) = (string(&state, "name"), said(&state, "value"))
                && !states.iter().any(|(known, _)| known == name)
            {
                states.push((name.to_owned(), value));
            }
        }
        all.push(Exposed {
            role: text("role"),
            name: text("name"),
            description: text("description"),
            value: text("value"),
            states,
        });
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Limits, read};

    fn heard(result: &str) -> Result<Vec<Exposed>, (&'static str, Option<usize>)> {
        let document = read(result, Limits::default()).unwrap();
        exposed(&document.root()).map_err(|error| (error.kind(), error.offset()))
    }

    #[test]
    fn the_tree_is_asked_for() {
        assert_eq!(
            tree(9, Some("S1")).as_str(),
            r#"{"id":9,"method":"Accessibility.getFullAXTree","params":{},"sessionId":"S1"}"#
        );
    }

    #[test]
    fn an_element_is_read_with_its_name_and_its_states() {
        let all = heard(
            r#"{"nodes":[
                {"ignored":true,"role":{"value":"none"}},
                {"ignored":false,"role":{"type":"role","value":"slider"},"name":{"value":"Size"},
                 "description":{"value":"In points"},"value":{"type":"number","value":12.5},
                 "properties":[
                    {"name":"focusable","value":{"value":true}},
                    {"name":"required","value":{"value":false}},
                    {"name":"focusable","value":{"value":"again"}},
                    {"name":"valuemax","value":{"value":72}},
                    {"name":"labelledby","value":{"relatedNodes":[]}},
                    {"name":"root","value":{"value":null}},
                    {"value":{"value":"nameless"}},
                    {"name":"orientation","value":{"value":"vertical"}}]},
                {"ignored":false}]}"#,
        )
        .unwrap();
        assert_eq!(all.len(), 2);
        let slider = &all[0];
        assert_eq!(
            (
                &*slider.role,
                &*slider.name,
                &*slider.description,
                &*slider.value
            ),
            ("slider", "Size", "In points", "12.5")
        );
        let states = [
            ("focusable", "true"),
            ("required", "false"),
            ("valuemax", "72"),
            ("orientation", "vertical"),
        ];
        assert_eq!(
            slider.states,
            states.map(|(name, value)| (name.to_owned(), value.to_owned()))
        );
        assert_eq!(slider.state("orientation"), Some("vertical"));
        assert_eq!(slider.state("labelledby"), None);
        assert_eq!((all[1].role.as_str(), all[1].states.len()), ("", 0));
    }

    #[test]
    fn a_tree_that_is_none_is_refused_where_it_is_wrong() {
        let malformed = |at| Err(("malformed", Some(at)));
        assert_eq!(heard("{}"), malformed(0));
        assert_eq!(heard(r#"{"nodes":{}}"#), malformed(0));
        assert_eq!(heard(r#"{"nodes":[7]}"#), malformed(10));
        assert_eq!(heard(r#"{"nodes":[{"ignored":0}]}"#), malformed(10));
        assert_eq!(heard(r#"{"nodes":[]}"#), Ok(Vec::new()));
    }
}
