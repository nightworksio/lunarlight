//! How a new value is written in place of an old one.

use std::fmt::Write;

use super::{Layout, Style};

/// The texts `value` may be written as where a value laid out as `layout`
/// is, the one most like it first. Between double quotes, escaped as YAML
/// and TOML both read it, comes last: it holds any text.
pub(super) fn candidates(value: &str, layout: &Layout) -> Vec<String> {
    let line = !value.contains(['\n', '\r']);
    let mut texts = Vec::new();
    match layout {
        Layout::Inline(Style::Plain) if plain(value) => texts.push(value.to_owned()),
        Layout::Inline(Style::Single) if line => {
            texts.push(format!("'{}'", value.replace('\'', "''")));
        }
        Layout::Block {
            head,
            indent,
            end,
            newline,
        } => {
            let lines: Vec<String> = value
                .trim_end_matches('\n')
                .split('\n')
                .map(|line| format!("{indent}{line}"))
                .collect();
            texts.push(format!("{head}{newline}{}{end}", lines.join(newline)));
            // The block ended in a line end, which a value between quotes
            // does not hold.
            texts.push(format!("{}{end}", double(value, false)));
            return texts;
        }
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

/// `value` between `"`, escaped as YAML and TOML both read it. A line end
/// is written as it is where `lines` says so.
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

/// Whether `value` holds a control character other than a tab, which
/// neither language writes as it is.
fn control(value: &str) -> bool {
    value.contains(|char: char| char.is_control() && char != '\t')
}

/// Whether YAML reads `value` written without quotes as the same text.
///
/// What is refused here would read as another type, a comment, a key or an
/// indicator. What passes is still read back before it is kept, so this
/// need only be careful, not complete.
fn plain(value: &str) -> bool {
    let first = value.chars().next();
    !value.is_empty()
        && value.trim() == value
        && !control(value)
        && !value.contains(": ")
        && !value.contains(" #")
        && !value.ends_with(':')
        && !first
            .is_some_and(|first| "-?:,[]{}#&*!|>'\"%@`".contains(first) || first.is_ascii_digit())
        && !matches!(
            value.to_lowercase().as_str(),
            "null"
                | "~"
                | "true"
                | "false"
                | "yes"
                | "no"
                | "on"
                | "off"
                | "y"
                | "n"
                | ".inf"
                | ".nan"
        )
}

#[cfg(test)]
mod tests;
