//! How a new TOML string is written in place of an old one, each between
//! double quotes as `lunarlight-toml` writes a string. YAML front matter is
//! written by `lunarlight-yaml`.

use lunarlight_toml::quoted;

use super::{Layout, Style};

/// The texts `value` may be written as where a TOML string laid out as
/// `layout` is, the one most like it first. Between double quotes comes
/// last: it holds any text.
pub(super) fn candidates(value: &str, layout: &Layout) -> Vec<String> {
    let line = !value.contains(['\n', '\r']);
    let mut texts = Vec::new();
    match layout {
        Layout::Inline(Style::LiteralString)
            if line && !value.contains('\'') && !control(value) =>
        {
            texts.push(format!("'{value}'"));
        }
        Layout::Multiline {
            style: Style::MultilineLiteral,
            open,
        } if !value.contains("'''") && !control(&value.replace(['\n', '\r'], "")) => {
            texts.push(format!("'''{open}{value}'''"));
        }
        // `"""…"""`: each line of the value escaped as between `"`, with
        // the line ends between them as they are.
        Layout::Multiline {
            style: Style::MultilineBasic,
            open,
        } => {
            let lines: Vec<String> = value.split('\n').map(between).collect();
            texts.push(format!("\"\"\"{open}{}\"\"\"", lines.join("\n")));
        }
        Layout::Inline(_) | Layout::Multiline { .. } => {}
    }
    texts.push(quoted(value));
    texts
}

/// What [`quoted`] writes of `line` between its double quotes.
fn between(line: &str) -> String {
    let written = quoted(line);
    written
        .get(1..written.len().saturating_sub(1))
        .unwrap_or_default()
        .to_owned()
}

/// Whether `value` holds a control character other than a tab, which a
/// TOML literal string cannot hold: it has no escapes.
fn control(value: &str) -> bool {
    value.contains(|char: char| char.is_control() && char != '\t')
}

#[cfg(test)]
mod tests;
