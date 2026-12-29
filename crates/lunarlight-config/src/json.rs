//! A value at a path of a JSON file, read and set as `lunarlight-json`
//! reads and edits one: a step is a key of an object, or the index of an
//! item where the path has reached an array.

use lunarlight_json::{Limits as Bounds, New, Node, Options, Step, Value, parse};
use lunarlight_lines::Ends;

use crate::lined::lines;
use crate::path::{index, is_count};
use crate::{Error, Kind, Limits};

/// The value at `path` as text: a string as it reads, a whole number as it
/// is written, a boolean as `true` or `false`, and nothing for any other.
pub(crate) fn get(text: &str, path: &[&str], limits: Limits) -> Result<Option<String>, Error> {
    lines(text, limits)?;
    let document = parse(text, &options(limits)).map_err(|error| refused(&error, text))?;
    let (_, node) = followed(document.root(), path);
    Ok(node.and_then(|node| match node.value() {
        Value::String(text) => Some(text.to_owned()),
        Value::Number(written) if is_whole(written) => Some(written.to_owned()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }))
}

/// `text` with the value at `path` set to `value`, the keys on the way
/// added: a number where a whole number is there and `value` is one, a
/// boolean where a boolean is and `value` is one, and a string otherwise.
pub(crate) fn set(text: &str, path: &[&str], value: &str, limits: Limits) -> Result<String, Error> {
    lines(text, limits)?;
    let document = parse(text, &options(limits)).map_err(|error| refused(&error, text))?;
    let (steps, old) = followed(document.root(), path);
    let new = match old.map(|node| (node.value(), node.span().start)) {
        // What it holds would go without a word, so it is not written over.
        Some((Value::Array(_) | Value::Object(_), at)) => {
            return Err(Error::placed(Kind::NotScalar, text, Ends::All, at).about(path));
        }
        Some((Value::Number(written), _)) if is_whole(written) && is_whole(value) => {
            New::number(value).map_err(|error| refused(&error, text))?
        }
        Some((Value::Bool(_), _)) if matches!(value, "true" | "false") => {
            New::Bool(value == "true")
        }
        _ => New::String(value),
    };
    let written = document
        .put(&steps, &new)
        .and_then(|edits| edits.apply(text))
        .map_err(|error| refused(&error, text))?;
    lines(&written, limits)?;
    Ok(written)
}

/// What the file is read within: its bytes and its lines are counted
/// before it is read and once it is written, and the reader is held to the
/// same bytes, so that an edit writes no further than they reach: what a
/// wide indentation nests grows with the square of how deep it goes.
fn options(limits: Limits) -> Options {
    Options::new().limits(Bounds::new().bytes(limits.most_bytes()))
}

/// The JSON reader's refusal of `text`, or of an edit of it: an edit past
/// the bytes is refused as a file past them is, where the edit is, on the
/// lines JSON has.
fn refused(error: &lunarlight_json::Error, text: &str) -> Error {
    let kind = match error.reason() {
        lunarlight_json::Kind::TooLarge { limit } => Kind::TooLarge { limit },
        reason => Kind::Json(reason),
    };
    Error::placed(kind, text, Ends::All, error.at())
}

/// The steps of `path` from `root`, each an index where it has reached an
/// array and a key otherwise, and the value they lead to, where they do.
fn followed<'d, 'p>(root: Node<'d>, path: &[&'p str]) -> (Vec<Step<'p>>, Option<Node<'d>>) {
    let mut node = Some(root);
    let mut steps = Vec::with_capacity(path.len());
    for key in path.iter().copied() {
        let step = match (node.map(|node| node.value()), index(key)) {
            (Some(Value::Array(_)), Some(index)) => Step::Index(index),
            _ => Step::Key(key),
        };
        node = node.and_then(|node| node.get(step));
        steps.push(step);
    }
    (steps, node)
}

/// Whether `written` is a whole number as JSON writes one, with no
/// fraction and no exponent.
fn is_whole(written: &str) -> bool {
    is_count(written.strip_prefix('-').unwrap_or(written))
}

#[cfg(test)]
mod tests;
