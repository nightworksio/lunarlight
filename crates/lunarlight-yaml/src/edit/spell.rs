//! How a new scalar and a new key are written, so that each reads back as
//! itself.
//!
//! A value is written in the style the value it replaces was written in
//! where that style can hold it, so a file whose author quoted every string
//! keeps quoting them. Text is written plainly only where the core schema
//! reads it back as the same text and no reader could take it for anything
//! else; in single quotes where it holds no line break and nothing that
//! does not print; and in double quotes, which hold anything, otherwise.
//!
//! The rules are a little stricter than YAML's own, so that a reader of
//! YAML 1.1, which breaks lines at more characters, reads the same lines.
//! What it reads as a type of its own, such as `no`, is quoted for it where
//! the caller asks, with [`Quoting::Yaml11`].

use std::fmt::Write as _;

use saphyr_parser::ScalarStyle;

use super::Scalar;
use crate::Quoting;
use crate::scalar::{Plain, plain, yaml11};

/// `value` as it is written where a scalar written in `old` stood, or
/// under a new key where there was none. `flow` says the scalar stands
/// inside a flow collection, where `,`, `[`, `]`, `{` and `}` end a plain
/// one, and `quoting` which readers a text is quoted for.
pub(crate) fn scalar(
    value: Scalar<'_>,
    old: Option<ScalarStyle>,
    flow: bool,
    quoting: Quoting,
) -> String {
    match value {
        Scalar::Null => "null".to_owned(),
        Scalar::Bool(true) => "true".to_owned(),
        Scalar::Bool(false) => "false".to_owned(),
        Scalar::Integer(number) => number.to_string(),
        Scalar::Text(text) => match old {
            Some(ScalarStyle::DoubleQuoted) => double(text),
            Some(ScalarStyle::SingleQuoted) if single_fits(text) => single(text),
            _ if plain_fits(text, flow, quoting) => text.to_owned(),
            _ if single_fits(text) => single(text),
            _ => double(text),
        },
        Scalar::Tagged { tag, text } => {
            format!("{tag} {}", scalar(Scalar::Text(text), old, flow, quoting))
        }
    }
}

/// Whether `tag` is a tag as YAML writes one: `!name`, `!!name` or
/// `!handle!name`, `!` alone, or a verbatim `!<name>`. A name is characters
/// of a URI, but for `!`, `,`, `[` and `]`, which a verbatim one alone may
/// hold: they end any other, or part it.
pub(super) fn is_tag(tag: &str) -> bool {
    if let Some(name) = tag.strip_prefix("!<") {
        let name = name.strip_suffix('>').unwrap_or_default();
        return !name.is_empty() && uri(name, b"!,[]");
    }
    let Some(name) = tag.strip_prefix('!') else {
        return false;
    };
    match name.split_once('!') {
        Some((handle, name)) => {
            let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
            handle.bytes().all(word) && !name.is_empty() && uri(name, b"")
        }
        None => uri(name, b""),
    }
}

/// Whether `text` is characters of a URI, a `%` with two hexadecimal digits
/// after it, and any of `more`.
fn uri(text: &str, more: &[u8]) -> bool {
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        let fits = if byte == b'%' {
            let mut digit = || bytes.next().is_some_and(|byte| byte.is_ascii_hexdigit());
            digit() && digit()
        } else {
            byte.is_ascii_alphanumeric()
                || b"-#;/?:@&=+$_.~*'()".contains(&byte)
                || more.contains(&byte)
        };
        if !fits {
            return false;
        }
    }
    true
}

/// `name` as a mapping's key is written, one in braces where `flow` says so:
/// plainly where it reads back as itself, to the readers `quoting` names,
/// and is no merge key, quoted otherwise.
pub(crate) fn key(name: &str, flow: bool, quoting: Quoting) -> String {
    if name != "<<" && plain_fits(name, flow, quoting) {
        name.to_owned()
    } else if single_fits(name) {
        single(name)
    } else {
        double(name)
    }
}

/// Whether `character` stands in a line as itself in every reader: one
/// YAML prints, that ends no line in YAML 1.1 either (`U+0085`, `U+2028`
/// and `U+2029` do there), and is no byte order mark.
pub(super) fn stands(character: char) -> bool {
    matches!(character,
        '\t'
        | ' '..='~'
        | '\u{A0}'..='\u{2027}'
        | '\u{202A}'..='\u{D7FF}'
        | '\u{E000}'..='\u{FEFE}'
        | '\u{FF00}'..='\u{FFFD}'
        | '\u{10000}'..='\u{10FFFF}')
}

/// Whether `text` can be written between single quotes: every character
/// stands as itself.
fn single_fits(text: &str) -> bool {
    text.chars().all(stands)
}

/// The characters that cannot start a plain scalar, as YAML's indicators.
const INDICATORS: &[char] = &[
    '-', '?', ':', ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '\'', '"', '%', '@', '`',
];

/// The characters that end a plain scalar inside a flow collection.
const FLOW: &[char] = &[',', '[', ']', '{', '}', ':'];

/// Whether the plain scalar `text` is text to the readers `quoting` names,
/// and no null, boolean, number or any other type of theirs.
pub(super) fn is_text(text: &str, quoting: Quoting) -> bool {
    matches!(plain(text), Ok(Plain::Text)) && (quoting == Quoting::Core || !yaml11::typed(text))
}

/// Whether `text` can be written plainly: the readers `quoting` names read
/// it as text; it starts with no indicator and no space, ends with no space
/// and no `:`, holds no tab, no `: `, no ` #` and nothing that does not
/// stand as itself, and is no document marker. Inside a flow collection it
/// holds none of `,[]{}:` either.
fn plain_fits(text: &str, flow: bool, quoting: Quoting) -> bool {
    let Some(first) = text.chars().next() else {
        return false;
    };
    is_text(text, quoting)
        && !INDICATORS.contains(&first)
        && first != ' '
        && !text.ends_with([' ', ':'])
        && !text.contains(['\t'])
        && !text.contains(": ")
        && !text.contains(" #")
        && !text.starts_with("...")
        && text.chars().all(stands)
        && !(flow && text.contains(FLOW))
}

/// `text` between single quotes, each quote in it written twice.
fn single(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// `text` between double quotes, with `"` and `\` escaped, and every
/// character that does not stand as itself, the tab among them, written as
/// YAML's escape for it.
///
/// It follows YAML 1.2's escapes of a double-quoted scalar (section 5.7).
/// The escapes of ci, markdown, xml, TOML, codegen and shown look alike and
/// each follows the definition of its own reader, so none is shared with
/// another.
fn double(text: &str) -> String {
    let mut written = String::with_capacity(text.len().saturating_add(2));
    written.push('"');
    for character in text.chars() {
        match character {
            '"' => written.push_str("\\\""),
            '\\' => written.push_str("\\\\"),
            '\0' => written.push_str("\\0"),
            '\u{7}' => written.push_str("\\a"),
            '\u{8}' => written.push_str("\\b"),
            '\t' => written.push_str("\\t"),
            '\n' => written.push_str("\\n"),
            '\u{B}' => written.push_str("\\v"),
            '\u{C}' => written.push_str("\\f"),
            '\r' => written.push_str("\\r"),
            '\u{1B}' => written.push_str("\\e"),
            other if stands(other) => written.push(other),
            // Writing to a `String` cannot fail, so the result says nothing.
            // The last character below `U+0100` that does not stand is
            // `U+009F`; the first above it is `U+2028`.
            other if u32::from(other) <= 0x9F => {
                let _ = write!(written, "\\x{:02x}", u32::from(other));
            }
            other => {
                let _ = write!(written, "\\u{:04x}", u32::from(other));
            }
        }
    }
    written.push('"');
    written
}

#[cfg(test)]
mod tests;
