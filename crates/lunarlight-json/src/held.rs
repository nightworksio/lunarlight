//! JSON as `serde_json` holds it, for a caller whose values are
//! `serde_json::Value`s: such a value written canonically, and a value read
//! here handed over as one.
//!
//! A caller that holds a document as a `serde_json::Value` and hashes or
//! signs it would otherwise write it as text and read that text again here,
//! within limits that mean nothing for a value it already holds. Both walk
//! the tree with a list of what is open, as the rest of the crate does, so
//! no depth of nesting overflows the stack.

use serde_json::{Map, Number, Value as Held};

use crate::canonical::{Integers, quote, utf16_order, written};
use crate::{Error, Kind, Node, Value};

/// `value` written as RFC 8785 writes it, as
/// [`Document::canonical`](crate::Document::canonical) writes the same
/// value read from text.
///
/// An object `serde_json` holds has each key once, so none is refused as
/// repeated. A number is read as the text `serde_json` writes it as: an
/// integer is then checked as `integers` asks, as one written in a text
/// is, and a double is written as ECMAScript writes it.
///
/// ```
/// use lunarlight_json::{Integers, Kind, canonical};
/// use serde_json::json;
///
/// let value = json!({ "b": [1, 4.5, "x"], "a": null });
/// assert_eq!(canonical(&value, Integers::Exact)?, r#"{"a":null,"b":[1,4.5,"x"]}"#);
/// assert_eq!(
///     canonical(&json!(9_007_199_254_740_993_u64), Integers::Exact),
///     Err(Kind::Inexact)
/// );
/// # Ok::<(), Kind>(())
/// ```
///
/// # Errors
///
/// [`Kind::Inexact`] for an integer that `integers` refuses, and
/// [`Kind::Overflow`] for a number past the largest double, which only a
/// `serde_json` built to keep numbers as they are written holds.
pub fn canonical(value: &Held, integers: Integers) -> Result<String, Kind> {
    let mut out = String::new();
    let mut open: Vec<Open<'_>> = Vec::new();
    let mut next = Some(value);
    loop {
        if let Some(value) = next.take() {
            match value {
                Held::Null => out.push_str("null"),
                Held::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
                Held::Number(number) => out.push_str(&written(&number.to_string(), integers)?),
                Held::String(text) => quote(&mut out, text),
                Held::Array(items) => {
                    out.push('[');
                    open.push(Open {
                        close: ']',
                        rest: items.iter().rev().map(|item| (None, item)).collect(),
                        started: false,
                    });
                }
                Held::Object(members) => {
                    out.push('{');
                    let mut rest: Vec<(Option<&str>, &Held)> = members
                        .iter()
                        .map(|(key, member)| (Some(key.as_str()), member))
                        .collect();
                    // Last first, as the list is taken from its end.
                    rest.sort_by(|(left, _), (right, _)| {
                        utf16_order(right.unwrap_or_default(), left.unwrap_or_default())
                    });
                    open.push(Open {
                        close: '}',
                        rest,
                        started: false,
                    });
                }
            }
        }
        let Some(top) = open.last_mut() else {
            return Ok(out);
        };
        if let Some((key, child)) = top.rest.pop() {
            if top.started {
                out.push(',');
            }
            top.started = true;
            if let Some(key) = key {
                quote(&mut out, key);
                out.push(':');
            }
            next = Some(child);
        } else {
            out.push(top.close);
            open.pop();
        }
    }
}

/// An array or object being written: what closes it, its children still
/// to write, last first, each with its key where it is a member, and
/// whether one has been written.
struct Open<'v> {
    close: char,
    rest: Vec<(Option<&'v str>, &'v Held)>,
    started: bool,
}

/// An array or object being built: the node it is made of, what is built
/// of it so far, and its children still to build, last first.
struct Building<'a> {
    node: Node<'a>,
    held: Container,
    rest: Vec<Node<'a>>,
}

/// What an array or an object being built holds so far: its items, or its
/// members by key. Only these two have children, so only these are open.
enum Container {
    Array(Vec<Held>),
    Object(Map<String, Held>),
}

impl Container {
    /// What it holds, as `serde_json` holds it.
    fn held(self) -> Held {
        match self {
            Self::Array(items) => Held::Array(items),
            Self::Object(members) => Held::Object(members),
        }
    }
}

impl<'a> Node<'a> {
    /// The value as `serde_json` holds it, built from what is read here,
    /// for a caller whose values are `serde_json::Value`s: what
    /// `serde_json` reads of the value's text, with no text written or
    /// read again.
    ///
    /// Of a key an object has twice, the later member is kept, as
    /// `serde_json` keeps it. A number is read as `serde_json` reads its
    /// text: an integer that no 64 bits hold as a double.
    ///
    /// ```
    /// use lunarlight_json::{Options, parse};
    /// use serde_json::json;
    ///
    /// let document = parse(r#"{"a": [1, 2.5, "x"], "b": {"c": null}}"#, &Options::new())?;
    /// assert_eq!(
    ///     document.root().to_serde()?,
    ///     json!({ "a": [1, 2.5, "x"], "b": { "c": null } })
    /// );
    /// # Ok::<(), lunarlight_json::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::Overflow`] at a number past the largest double, which
    /// `serde_json` holds no number for.
    pub fn to_serde(&self) -> Result<Held, Error> {
        let mut open: Vec<Building<'a>> = Vec::new();
        let mut next = *self;
        loop {
            let mut made = match next.value() {
                Value::Array(array) => {
                    let mut rest: Vec<Node<'a>> = array.items().collect();
                    rest.reverse();
                    open.push(Building {
                        node: next,
                        held: Container::Array(Vec::with_capacity(rest.len())),
                        rest,
                    });
                    None
                }
                Value::Object(object) => {
                    let mut rest: Vec<Node<'a>> = object.members().collect();
                    rest.reverse();
                    open.push(Building {
                        node: next,
                        held: Container::Object(Map::new()),
                        rest,
                    });
                    None
                }
                Value::Null => Some((next, Held::Null)),
                Value::Bool(flag) => Some((next, Held::Bool(flag))),
                Value::String(text) => Some((next, Held::String(text.to_owned()))),
                Value::Number(raw) => {
                    let number = raw.parse::<Number>().map_err(|_| {
                        Error::new(Kind::Overflow, next.document().text(), next.span().start)
                    })?;
                    Some((next, Held::Number(number)))
                }
            };
            loop {
                let Some(top) = open.last_mut() else {
                    // Nothing is open, so what was made last is the value
                    // itself.
                    return Ok(made.map(|(_, held)| held).unwrap_or_default());
                };
                if let Some((node, held)) = made.take() {
                    match &mut top.held {
                        Container::Array(items) => items.push(held),
                        Container::Object(members) => {
                            members.insert(node.name().to_owned(), held);
                        }
                    }
                }
                if let Some(child) = top.rest.pop() {
                    next = child;
                    break;
                }
                made = open.pop().map(|built| (built.node, built.held.held()));
            }
        }
    }
}

#[cfg(test)]
mod tests;
