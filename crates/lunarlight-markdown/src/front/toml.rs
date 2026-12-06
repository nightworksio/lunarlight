//! The text values of TOML front matter, by the keys of the tables that
//! lead to them.

use toml::de::{DeTable, DeValue};

use super::{Found, Layout, Style};
use crate::Kind;

/// Every string in `written` that is in tables alone, with where it is
/// written and how. Tables and arrays nest at most `depth` deep, the
/// document's own table counting as one.
pub(super) fn fields(written: &str, depth: usize) -> Result<Vec<Found>, (Kind, usize)> {
    let table = DeTable::parse(written).map_err(|error| {
        let at = error.span().map_or(0, |span| span.start);
        (Kind::FrontMatter, at)
    })?;
    if depth == 0 {
        return Err((Kind::TooDeep { limit: depth }, 0));
    }
    let mut fields = Vec::new();
    strings(
        written,
        table.get_ref(),
        &mut Vec::new(),
        depth,
        &mut fields,
    )?;
    Ok(fields)
}

/// The strings of `table`, at `path`, into `fields`.
fn strings(
    written: &str,
    table: &DeTable<'_>,
    path: &mut Vec<String>,
    depth: usize,
    fields: &mut Vec<Found>,
) -> Result<(), (Kind, usize)> {
    for (key, value) in table {
        path.push(key.get_ref().to_string());
        let at = value.span();
        match value.get_ref() {
            DeValue::String(text) => {
                let raw = written.get(at.clone()).unwrap_or_default();
                fields.push((path.clone(), text.to_string(), at, layout(raw)));
            }
            DeValue::Table(inner) => {
                within(path.len(), depth, at.start)?;
                strings(written, inner, path, depth, fields)?;
            }
            DeValue::Array(_) => nested(value.get_ref(), path.len(), depth, at.start)?,
            DeValue::Integer(_)
            | DeValue::Float(_)
            | DeValue::Boolean(_)
            | DeValue::Datetime(_) => {}
        }
        path.pop();
    }
    Ok(())
}

/// Refuses a collection `level` within the document's table, at `at`, if
/// that is deeper than `depth`.
fn within(level: usize, depth: usize, at: usize) -> Result<(), (Kind, usize)> {
    if level >= depth {
        return Err((Kind::TooDeep { limit: depth }, at));
    }
    Ok(())
}

/// Refuses an array, and what is in it, nested deeper than `depth`. What
/// is in an array is no field, so only its depth is read.
fn nested(value: &DeValue<'_>, level: usize, depth: usize, at: usize) -> Result<(), (Kind, usize)> {
    let children: Vec<_> = match value {
        DeValue::Array(array) => array.iter().collect(),
        DeValue::Table(table) => table.values().collect(),
        _ => return Ok(()),
    };
    within(level, depth, at)?;
    for child in children {
        nested(
            child.get_ref(),
            level.saturating_add(1),
            depth,
            child.span().start,
        )?;
    }
    Ok(())
}

/// How the string written as `raw` is laid out.
fn layout(raw: &str) -> Layout {
    // TOML leaves out a line end right after the opening quotes, so it is
    // kept to be written again.
    let open = |after: &str| {
        ["\r\n", "\n"]
            .into_iter()
            .find(|end| after.starts_with(end))
            .unwrap_or_default()
    };
    if let Some(after) = raw.strip_prefix("\"\"\"") {
        Layout::Multiline {
            style: Style::MultilineBasic,
            open: open(after),
        }
    } else if let Some(after) = raw.strip_prefix("'''") {
        Layout::Multiline {
            style: Style::MultilineLiteral,
            open: open(after),
        }
    } else if raw.starts_with('\'') {
        Layout::Inline(Style::LiteralString)
    } else {
        Layout::Inline(Style::Basic)
    }
}
