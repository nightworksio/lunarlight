//! A value as an environment file spells it, and the value it spells.
//!
//! Compose reads this file and expands `$NAME` and `${NAME}` in every value
//! that is not single-quoted. A value that reaches a settings file is often
//! read out of a file a container wrote about itself, so a value written as
//! it came would let one container have Compose fill its own setting with
//! another's secret. A value is therefore written so that Compose reads
//! back exactly that value, and read the way Compose reads it, so that the
//! program and the stack never hold two ideas of one setting.
//!
//! The reading follows Compose's own. A value in double quotes takes the
//! backslash escapes `\\`, `\"` and `\$` and the control characters `\a`,
//! `\b`, `\f`, `\n`, `\r`, `\t` and `\v`, and `$$` stands for one `$`; any
//! other backslash is itself. A value in single quotes is taken as written
//! apart from `\'`. Either may go on over several lines, up to its closing
//! quote, and anything after that quote on its line is no part of it. An
//! unquoted value ends at ` #` and loses the white space before it, all
//! that Unicode counts as white space, and `$$` stands for one `$` there
//! too.

use super::Value;

/// Whether a value can be written as it is, with nothing in it Compose
/// reads as anything but itself.
fn plain(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"_-./:@+,=%~".contains(&byte))
}

/// The value as it is written into the file: as it is where it is plain,
/// and otherwise in double quotes with every `\`, `"` and `$` escaped, and
/// `\n` and `\r` written as their escapes so that the value stays on its
/// line, which Compose reads back as exactly this value and expands nothing
/// in.
pub(super) fn written(value: &str) -> String {
    if plain(value) {
        return value.to_owned();
    }
    let mut out = String::with_capacity(value.len().saturating_add(2));
    out.push('"');
    for character in value.chars() {
        match character {
            '\\' | '"' | '$' => {
                out.push('\\');
                out.push(character);
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// The value as it is written before `tail`, what stays of its line after
/// it: as [`written`] writes it, and in double quotes where it is plain and
/// Compose would read `tail`, or a comment right after the `=`, as more of
/// it. A quoted value ends at its quote, and whatever follows on the line
/// is not read; a plain one runs on to ` #`.
pub(super) fn written_before(value: &str, tail: &str) -> String {
    let out = written(value);
    let line = format!("{out}{tail}");
    if !plain(value) || bare(line.trim_start_matches([' ', '\t'])) == out {
        return out;
    }
    format!("\"{value}\"")
}

/// The value of a quoted setting whose quote is at byte `at` of `text`,
/// and the byte its closing quote is at: none where `at` holds no quote, or
/// no quote closes it, which Compose refuses outright.
pub(super) fn closed(text: &str, at: usize) -> Option<(Value, usize)> {
    let rest = text.get(at..)?;
    let quote = rest
        .chars()
        .next()
        .filter(|first| matches!(first, '"' | '\''))?;
    let mut inside = String::new();
    let mut escaping = false;
    for (offset, character) in rest.char_indices().skip(1) {
        if character == quote && !escaping {
            let value = if quote == '"' {
                let escaped = escapes(&inside);
                Value {
                    refers: refers(&escaped),
                    text: dollars(&escaped),
                    inherits: false,
                }
            } else {
                Value {
                    text: inside,
                    refers: false,
                    inherits: false,
                }
            };
            return Some((value, at.saturating_add(offset)));
        }
        if escaping {
            escaping = false;
            if character != quote {
                inside.push('\\');
            }
            inside.push(character);
        } else if character == '\\' {
            escaping = true;
        } else {
            inside.push(character);
        }
    }
    None
}

/// The value of a setting whose text after its `=` is `raw` and holds no
/// quoted value: [`bare`], and `$$` read as one `$`. An opening quote
/// nothing closes is a value Compose refuses; the text is kept as written,
/// which is what the operator will find there.
pub(super) fn unquoted(raw: &str) -> Value {
    let text = raw.trim_start_matches([' ', '\t']);
    if text.starts_with(['"', '\'']) {
        return Value {
            text: text.to_owned(),
            refers: false,
            inherits: false,
        };
    }
    let value = bare(text);
    Value {
        text: dollars(value),
        refers: refers(value),
        inherits: false,
    }
}

/// The value an unquoted `text` holds, from its first byte: up to ` #`, and
/// white space at its end gone, all that Unicode counts as white space, as
/// Compose trims it. What follows is a comment, or white space before one,
/// which is not the value's.
pub(super) fn bare(text: &str) -> &str {
    let value = text.split_once(" #").map_or(text, |(value, _)| value);
    value.trim_end_matches(char::is_whitespace)
}

/// The escapes a double-quoted value takes, with `\$` kept as the `$$`
/// that stands for one `$` once [`dollars`] has read it.
fn escapes(inside: &str) -> String {
    let mut out = String::with_capacity(inside.len());
    let mut characters = inside.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        // What [`closed`] hands over never ends on a lone `\`: one there
        // escaped the closing quote, which then did not close it. Nor does
        // it hold `\"`, which it has already read as the quote alone.
        match characters.next().unwrap_or('\\') {
            '\\' => out.push('\\'),
            '$' => out.push_str("$$"),
            'a' => out.push('\u{7}'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'v' => out.push('\u{b}'),
            other => {
                out.push('\\');
                out.push(other);
            }
        }
    }
    out
}

/// Whether Compose expands a reference in `value`: a `$` that is not one
/// of a `$$`, before `{`, an ASCII letter or `_`.
fn refers(value: &str) -> bool {
    let mut bytes = value.bytes().peekable();
    while let Some(byte) = bytes.next() {
        if byte != b'$' {
            continue;
        }
        match bytes.peek() {
            Some(b'$') => {
                bytes.next();
            }
            Some(next) if *next == b'{' || *next == b'_' || next.is_ascii_alphabetic() => {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Every `$$` read as the one `$` it stands for, from the left.
fn dollars(value: &str) -> String {
    value.replace("$$", "$")
}

#[cfg(test)]
mod tests;
