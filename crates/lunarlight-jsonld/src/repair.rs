//! The raw line ends and tabs writers leave inside a block's strings, taken
//! as the escapes they stand for.
//!
//! JSON allows no control character in a string as it is written, and a
//! strict reader refuses a block whose text holds a line break pasted from
//! an editor into an answer or a step. Such blocks are common on real
//! pages, and the data in them is plain. So a carriage return, a line feed
//! or a tab inside a string is written as its escape, `\r`, `\n` or `\t`,
//! before the block is read, and nothing else is changed. Valid JSON has
//! no such character in a string, so this leaves it as it is, and a block
//! that is JSON reads as it would without it.

use std::borrow::Cow;

/// `text` with each carriage return, line feed and tab inside a string
/// written as its escape. A string is found as JSON finds one, from a `"`
/// to the next `"` that no `\` escapes, and a `\` keeps the character after
/// it as it is. Borrowed where nothing is changed.
pub(crate) fn repaired(text: &str) -> Cow<'_, str> {
    let mut written: Option<String> = None;
    let (mut inside, mut escaped) = (false, false);
    for (at, char) in text.char_indices() {
        let mut escape = None;
        if !inside {
            inside = char == '"';
        } else if escaped {
            escaped = false;
        } else if char == '\\' {
            escaped = true;
        } else if char == '"' {
            inside = false;
        } else {
            escape = escape_of(char);
        }
        match (escape, written.as_mut()) {
            (Some(escape), Some(written)) => written.push_str(escape),
            (Some(escape), None) => {
                let mut fresh = String::with_capacity(text.len().saturating_add(16));
                fresh.push_str(text.get(..at).unwrap_or_default());
                fresh.push_str(escape);
                written = Some(fresh);
            }
            (None, Some(written)) => written.push(char),
            (None, None) => {}
        }
    }
    written.map_or(Cow::Borrowed(text), Cow::Owned)
}

/// The escape JSON writes `char` with, where it is one this takes.
const fn escape_of(char: char) -> Option<&'static str> {
    match char {
        '\r' => Some("\\r"),
        '\n' => Some("\\n"),
        '\t' => Some("\\t"),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
