//! The text values of YAML front matter, by the keys of the mappings that
//! lead to them, as `lunarlight-yaml` reads them, and one of them set as it
//! edits a file.

use lunarlight_yaml::{Mapping, Options, Scalar, Value, Yaml};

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
    // Each mapping still to read, with the keys that lead to it.
    let mut open: Vec<(Vec<String>, Mapping<'_>)> = Vec::new();
    if let Value::Mapping(root) = document.root().value() {
        open.push((Vec::new(), root));
    }
    while let Some((keys, mapping)) = open.pop() {
        for (key, node) in mapping.members() {
            // A value written after its key is the key's own. One that
            // starts before it, or where it does, is one an alias names.
            if node.at() <= key.at() {
                continue;
            }
            let mut path = keys.clone();
            path.push(key.name().to_owned());
            match node.value() {
                Value::String(text) => {
                    // Its own text, past an anchor, a tag and the comments
                    // between them, as the reader finds it.
                    let at = node.text_at(written);
                    let layout = Layout::Inline(style(node.style()));
                    fields.push((path, text.to_owned(), at..at, layout));
                }
                Value::Mapping(inner) => open.push((path, inner)),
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
/// `lunarlight_yaml::Yaml::set` writes it, with every other byte as it was.
///
/// The text is read first, so what the reader refuses is refused here, and
/// the edit reads what it writes again. A bound that only the text it would
/// write passes is [`Kind::Unwritable`], whose place is the caller's to
/// say, so it comes back without one. A scalar written over another adds no
/// value and no depth, so the bounds it can pass are the text's bytes and
/// the bytes its values say.
pub(super) fn set(
    written: &str,
    path: &[&str],
    value: &str,
    options: &Options,
) -> Result<String, (Kind, Option<usize>)> {
    let refused = |error: lunarlight_yaml::Error| (kind(error.reason()), Some(error.at()));
    let mut file = Yaml::read(written, options).map_err(refused)?;
    file.set(path, Scalar::Text(value)).map_err(|error| {
        let bound = matches!(
            error.reason(),
            lunarlight_yaml::Kind::TooLarge { .. } | lunarlight_yaml::Kind::TooLong { .. }
        );
        if bound {
            (Kind::Unwritable, None)
        } else {
            refused(error)
        }
    })?;
    Ok(file.text().to_owned())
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
        lunarlight_yaml::Kind::TooLarge { most: limit } => Kind::TooLarge { most: limit },
        lunarlight_yaml::Kind::TooDeep { most: limit } => Kind::TooDeep { most: limit },
        lunarlight_yaml::Kind::Empty
        | lunarlight_yaml::Kind::NoPath
        | lunarlight_yaml::Kind::Mismatch
        | lunarlight_yaml::Kind::NotScalar => Kind::NoField,
        other => Kind::Yaml(other),
    }
}

/// How a value written in `written` is named here: as the reader names it,
/// and plain for a value that is no text, which is written so.
fn style(written: Option<lunarlight_yaml::Style>) -> Style {
    match written {
        Some(lunarlight_yaml::Style::Single) => Style::Single,
        Some(lunarlight_yaml::Style::Double) => Style::Double,
        Some(lunarlight_yaml::Style::Literal) => Style::Literal,
        Some(lunarlight_yaml::Style::Folded) => Style::Folded,
        _ => Style::Plain,
    }
}

#[cfg(test)]
mod tests;
