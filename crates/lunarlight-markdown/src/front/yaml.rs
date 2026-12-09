//! The text values of YAML front matter, by the keys of the mappings that
//! lead to them, as `lunarlight-yaml` reads them, and one of them set as it
//! edits a file.

use lunarlight_yaml::edit::{self, Scalar};
use lunarlight_yaml::{Mapping, Options, Value};

use super::{Found, Layout, Style};
use crate::Kind;

/// Every text value in `written` under keys alone, with where it is
/// written and how. What the reader refuses is refused, with where.
///
/// A value the core schema reads as no text, such as `12`, `true` or one
/// written as nothing, is no field, as a TOML integer is none. Nor is a
/// value in a list, or one an alias repeats: the field is where its anchor
/// is. The mappings are walked from a list of those still to read, so that
/// no depth of them costs the stack anything.
pub(super) fn fields(written: &str, options: &Options) -> Result<Vec<Found>, (Kind, usize)> {
    let document = match lunarlight_yaml::read(written, options) {
        Ok(document) => document,
        // Front matter of comments alone, or of nothing, has no field.
        Err(error) if error.reason() == lunarlight_yaml::Kind::Empty => return Ok(Vec::new()),
        Err(error) => return Err((kind(error.reason()), error.at())),
    };
    let mut fields = Vec::new();
    // Each mapping still to read, with the keys that lead to it and where
    // the text after its last value starts.
    let mut open: Vec<(Vec<String>, Mapping<'_>, usize)> = Vec::new();
    if let Value::Mapping(root) = document.root().value() {
        open.push((Vec::new(), root, written.len()));
    }
    while let Some((keys, mapping, end)) = open.pop() {
        let mut members = mapping.members().peekable();
        while let Some((key, node)) = members.next() {
            // A value written after its key is the key's own. One that
            // starts before it, or where it does, is one an alias names.
            if node.at() <= key.at() {
                continue;
            }
            let next = members.peek().map_or(end, |(key, _)| key.at());
            let mut path = keys.clone();
            path.push(key.name().to_owned());
            match node.value() {
                Value::String(text) => {
                    let (at, style) = place(written, node.at(), next, text.is_empty());
                    fields.push((path, text.to_owned(), at..at, Layout::Inline(style)));
                }
                Value::Mapping(inner) => open.push((path, inner, next)),
                Value::Null
                | Value::Bool(_)
                | Value::Integer(_)
                | Value::Float(_)
                | Value::Sequence(_) => {}
            }
        }
    }
    Ok(fields)
}

/// `written` with the scalar at `path` holding `value`, as
/// `lunarlight_yaml::edit::set` writes it, with every other byte as it was.
///
/// `edit::set` reads the text first, so what the reader refuses is refused
/// here, and reads what it writes again. A bound that only the text it
/// would write passes is [`Kind::Unwritable`], whose place is the caller's
/// to say, so it comes back without one. A scalar written over another
/// adds no value and no depth, so the bounds it can pass are the text's
/// bytes and the bytes its values say.
pub(super) fn set(
    written: &str,
    path: &[&str],
    value: &str,
    options: &Options,
) -> Result<String, (Kind, Option<usize>)> {
    edit::set(written, path, Scalar::Text(value), options).map_err(|error| {
        let reason = error.reason();
        let bound = matches!(
            reason,
            lunarlight_yaml::Kind::TooLarge { .. } | lunarlight_yaml::Kind::TooLong { .. }
        );
        if bound && lunarlight_yaml::read(written, options).is_ok() {
            (Kind::Unwritable, None)
        } else {
            (kind(reason), Some(error.at()))
        }
    })
}

/// What `lunarlight-yaml`'s refusal is named here.
///
/// A text that is not YAML is front matter not in its language, a bound
/// is the caller's own [`Limits`](crate::Limits), and a path that names no
/// scalar names no field, each named as it is for TOML. Every other
/// refusal is the reader's own, by its own name.
fn kind(reason: lunarlight_yaml::Kind) -> Kind {
    match reason {
        lunarlight_yaml::Kind::Syntax => Kind::FrontMatter,
        lunarlight_yaml::Kind::TooLarge { limit } => Kind::TooLarge { limit },
        lunarlight_yaml::Kind::TooDeep { limit } => Kind::TooDeep { limit },
        lunarlight_yaml::Kind::Empty
        | lunarlight_yaml::Kind::NoPath
        | lunarlight_yaml::Kind::Mismatch
        | lunarlight_yaml::Kind::NotScalar => Kind::NoField,
        other => Kind::Yaml(other),
    }
}

/// What YAML reads as white space between the parts of a node: a space, a
/// tab or a line end. Any other white space, such as a no-break space, is
/// part of what it is in.
const BLANK: [char; 4] = [' ', '\t', '\n', '\r'];

/// What ends an anchor or a tag beside white space: the indicators of a
/// flow collection, which neither holds.
const FLOW: [char; 5] = [',', '[', ']', '{', '}'];

/// Where the text of the scalar the reader places at `at` starts, and its
/// style. `next` is where what follows it starts, and `empty` says it reads
/// as the empty text.
///
/// The reader places a scalar at its anchor or its tag, where it has one,
/// so its own text starts after them and after any comment between them
/// and it. A value written as nothing after a tag is placed where a new one
/// would be written, after the tag; one written as `''`, `""` or a block of
/// no lines is at its quote or its block's mark.
fn place(written: &str, at: usize, next: usize, empty: bool) -> (usize, Style) {
    // One pass over the characters, each read as what the last left off
    // in, so that it ends whatever the text is.
    let mut within = Before::Gap;
    let mut properties = at;
    let span = written.get(at..next).unwrap_or_default();
    for (offset, char) in span.char_indices() {
        let here = at.saturating_add(offset);
        within = match (within, char) {
            (Before::Property, char) if BLANK.contains(&char) || FLOW.contains(&char) => {
                properties = here;
                Before::Gap
            }
            (Before::Comment, '\n' | '\r') => Before::Gap,
            (Before::Property | Before::Comment, _) => within,
            (Before::Gap, char) if BLANK.contains(&char) => Before::Gap,
            (Before::Gap, '&' | '!') => Before::Property,
            (Before::Gap, '#') => Before::Comment,
            (Before::Gap, char) => {
                let style = style(char);
                // A value written as nothing is followed by the next key,
                // which may start with any character but a block's mark.
                let quoted = |quote| {
                    span.get(offset..)
                        .is_some_and(|rest| rest.starts_with(quote))
                };
                let own = match style {
                    Style::Single => quoted("''"),
                    Style::Double => quoted("\"\""),
                    Style::Plain => false,
                    _ => true,
                };
                if empty && !own {
                    break;
                }
                return (here, style);
            }
        };
    }
    if within == Before::Property {
        properties = at.saturating_add(span.len());
    }
    (properties, Style::Plain)
}

/// The style of a scalar whose own text starts with `first`.
const fn style(first: char) -> Style {
    match first {
        '\'' => Style::Single,
        '"' => Style::Double,
        '|' => Style::Literal,
        '>' => Style::Folded,
        _ => Style::Plain,
    }
}

/// What is being read before a scalar's own text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    /// White space, or nothing yet.
    Gap,
    /// An anchor, after `&`, or a tag, after `!`. Either ends at white space
    /// or at a flow collection's indicator.
    Property,
    /// A comment, after `#`. It ends at the line's end.
    Comment,
}

#[cfg(test)]
mod tests;
