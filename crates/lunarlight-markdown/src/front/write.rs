//! How a new TOML string is written in place of an old one. YAML front
//! matter is written by `lunarlight-yaml`.

use std::fmt::Write;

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
        // `"""…"""`: the value escaped as between `"`, with its line ends as
        // they are.
        Layout::Multiline {
            style: Style::MultilineBasic,
            open,
        } => {
            let quoted = double(value, true);
            let inner = quoted
                .get(1..quoted.len().saturating_sub(1))
                .unwrap_or_default();
            texts.push(format!("\"\"\"{open}{inner}\"\"\""));
        }
        Layout::Inline(_) | Layout::Multiline { .. } => {}
    }
    texts.push(double(value, false));
    texts
}

/// `value` between `"`, escaped as TOML reads it. A line end is written as
/// it is where `lines` says so.
fn double(value: &str, lines: bool) -> String {
    let mut written = String::from("\"");
    for char in value.chars() {
        match char {
            '"' => written.push_str("\\\""),
            '\\' => written.push_str("\\\\"),
            '\n' if lines => written.push('\n'),
            '\n' => written.push_str("\\n"),
            '\t' => written.push_str("\\t"),
            '\r' => written.push_str("\\r"),
            char if char.is_control() => {
                let _ = write!(written, "\\u{:04X}", u32::from(char));
            }
            char => written.push(char),
        }
    }
    written.push('"');
    written
}

/// Whether `value` holds a control character other than a tab, which a
/// TOML literal string cannot hold: it has no escapes.
fn control(value: &str) -> bool {
    value.contains(|char: char| char.is_control() && char != '\t')
}

#[cfg(test)]
mod tests;
