//! The text values of TOML front matter, by the keys of the tables that
//! lead to them, as `lunarlight-toml` reads them.

use lunarlight_toml::{Error, Limits, Toml, Value};

use super::{Found, Layout, Style};
use crate::Kind;

/// Every string in `written` that is in tables alone, with where it is
/// written and how. Tables and arrays nest at most `depth` deep, the
/// document's own table counting as one.
///
/// What the reader refuses of TOML's structure is front matter not in its
/// language, where the reader stops, and so is a value written without
/// quotes that is spelt as no number, date or time of TOML's, where it is
/// written: front matter is TOML whole, as the site's generator reads it.
/// The front matter is already within the bytes its caller allows, so the
/// reader is given no bound of its own.
pub(super) fn fields(written: &str, depth: usize) -> Result<Vec<Found>, (Kind, usize)> {
    let refused = |error: Error| (Kind::FrontMatter, error.at().unwrap_or_default());
    let limits = Limits::new().bytes(usize::MAX).lines(usize::MAX);
    let file = Toml::read(written, limits).map_err(refused)?;
    file.spelling().map_err(refused)?;
    if depth == 0 {
        return Err((Kind::TooDeep { limit: depth }, 0));
    }
    let mut fields = Vec::new();
    strings(&file, &mut Vec::new(), depth, &mut fields)?;
    Ok(fields)
}

/// The strings of the table at `path` of `file`, into `fields`.
fn strings(
    file: &Toml,
    path: &mut Vec<String>,
    depth: usize,
    fields: &mut Vec<Found>,
) -> Result<(), (Kind, usize)> {
    for key in file.keys(path.as_slice()).unwrap_or_default() {
        path.push(key);
        let at = file.span(path.as_slice()).unwrap_or_default();
        if file.keys(path.as_slice()).is_some() {
            within(path.len(), depth, at.start)?;
            strings(file, path, depth, fields)?;
        } else if file.len(path.as_slice()).is_some() {
            nested(file, path, depth)?;
        } else if let Some(Value::Text(text)) = file.get(path.as_slice()) {
            let raw = file.text().get(at.clone()).unwrap_or_default();
            fields.push((path.clone(), text, at, layout(raw)));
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

/// Refuses the array or the table at `path` of `file`, and what is in it,
/// nested deeper than `depth`. What is in an array is no field, so only
/// its depth is read: an array of tables is an array, each of its items a
/// table.
fn nested(file: &Toml, path: &mut Vec<String>, depth: usize) -> Result<(), (Kind, usize)> {
    let steps: Vec<String> = match (file.len(path.as_slice()), file.keys(path.as_slice())) {
        (Some(items), _) => (0..items).map(|index| index.to_string()).collect(),
        (None, Some(keys)) => keys,
        (None, None) => return Ok(()),
    };
    let at = file.span(path.as_slice()).unwrap_or_default();
    within(path.len(), depth, at.start)?;
    for step in steps {
        path.push(step);
        nested(file, path, depth)?;
        path.pop();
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
