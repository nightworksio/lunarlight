//! The syntaxes of braces: Mustache's and i18next's `{{name}}`, and
//! vue-i18n's `{name}`.

use super::scan::{
    Found, Read, after, bounded, byte, char_end, closing, position, refused, run, slice,
};
use super::{Placeholder, PlaceholderErrorKind, PlaceholderKind};

/// The end of the first `close` at or after `from`, where there is one.
fn closed(text: &str, from: usize, close: &str) -> Option<usize> {
    let found = text.get(from..)?.find(close)?;
    Some(after(from, after(found, close.len())))
}

/// The placeholders of a Mustache template.
pub(super) fn mustache(text: &str) -> Read<Vec<Placeholder>> {
    bounded(text)?;
    let mut found = Found::default();
    let mut at = 0;
    while let Some(offset) = text.get(at..).and_then(|rest| rest.find("{{")) {
        let start = after(at, offset);
        let triple = text
            .get(start..)
            .is_some_and(|rest| rest.starts_with("{{{"));
        let (open, close) = if triple { (3, "}}}") } else { (2, "}}") };
        let inside = after(start, open);
        let end = closed(text, inside, close).map_or_else(
            || refused(PlaceholderErrorKind::Unterminated, start..text.len()),
            Ok,
        )?;
        at = end;
        let span = start..end;
        let held = slice(text, inside..end.saturating_sub(close.len())).trim_start();
        let (sigil, name) = if triple {
            ("{", held)
        } else {
            match held.chars().next() {
                Some('!') => continue,
                Some('=') => return refused(PlaceholderErrorKind::SetDelimiters, span),
                Some(sigil @ ('&' | '#' | '^' | '/' | '>')) => {
                    let width = sigil.len_utf8();
                    (
                        held.get(..width).unwrap_or_default(),
                        held.get(width..).unwrap_or_default(),
                    )
                }
                _ => ("", held),
            }
        };
        let name = name.trim();
        if name.is_empty() {
            return refused(PlaceholderErrorKind::EmptyName, span);
        }
        let conversion = match sigil {
            "" => None,
            "{" | "&" => Some("&".to_owned()),
            other => Some(other.to_owned()),
        };
        found.push(Placeholder {
            span,
            kind: PlaceholderKind::Named(name.to_owned()),
            format: sigil.to_owned(),
            conversion,
        })?;
    }
    Ok(found.placeholders)
}

/// The placeholders of an i18next message whose values are written between
/// `prefix` and `suffix`, neither of them empty.
pub(super) fn i18next(text: &str, prefix: &str, suffix: &str) -> Read<Vec<Placeholder>> {
    bounded(text)?;
    let mut found = Found::default();
    let mut at = 0;
    // The ends of the nestings being read, the innermost last: what a
    // nesting's options hold is read within them, and ends before its `)`.
    let mut within: Vec<usize> = Vec::new();
    loop {
        let to = within.last().copied().unwrap_or(text.len());
        let rest = text.get(at..to).unwrap_or_default();
        let value = rest.find(prefix);
        let nesting = rest.find("$t(");
        let (offset, nested) = match (value, nesting) {
            (None, None) => {
                // Past the nesting's `)`, or at the end of the message.
                if within.pop().is_none() {
                    break;
                }
                at = after(to, 1);
                continue;
            }
            // i18next fills in values before it nests, so a value and a
            // nesting that start at the same byte are the value.
            (Some(value), Some(nesting)) if nesting < value => (nesting, true),
            (Some(value), _) => (value, false),
            (None, Some(nesting)) => (nesting, true),
        };
        let start = after(at, offset);
        if nested {
            let placeholder = nest(text, start, to)?;
            at = after(start, 3);
            within.push(placeholder.span.end.saturating_sub(1));
            found.push(placeholder)?;
        } else {
            let placeholder = interpolation(text, start, to, prefix, suffix)?;
            at = placeholder.span.end;
            found.push(placeholder)?;
        }
    }
    Ok(found.placeholders)
}

/// The value i18next writes at `start`, `{{name}}`, `{{- name}}` or
/// `{{name, format}}` with its default delimiters, which ends before `to`.
/// Its suffix is the first after its prefix.
fn interpolation(
    text: &str,
    start: usize,
    to: usize,
    prefix: &str,
    suffix: &str,
) -> Read<Placeholder> {
    let inside = after(start, prefix.len());
    let end = closed(slice(text, 0..to), inside, suffix).map_or_else(
        || refused(PlaceholderErrorKind::Unterminated, start..to),
        Ok,
    )?;
    let span = start..end;
    let held = slice(text, inside..end.saturating_sub(suffix.len())).trim();
    let (unescaped, held) = held
        .strip_prefix('-')
        .map_or((false, held), |rest| (true, rest.trim_start()));
    let (name, formats) = held.split_once(',').unwrap_or((held, ""));
    let (name, formats) = (name.trim(), formats.trim());
    if name.is_empty() {
        return refused(PlaceholderErrorKind::EmptyName, span);
    }
    let format = match (unescaped, formats.is_empty()) {
        (true, true) => "-".to_owned(),
        (true, false) => format!("- {formats}"),
        (false, _) => formats.to_owned(),
    };
    // i18next finds a format by its name in small letters.
    let conversion = (!formats.is_empty()).then(|| {
        top_level(formats)
            .iter()
            .map(|format| {
                let name = format.split('(').next().unwrap_or_default();
                name.trim().to_lowercase()
            })
            .collect::<Vec<_>>()
            .join(",")
    });
    Ok(Placeholder {
        span,
        kind: PlaceholderKind::Named(name.to_owned()),
        format,
        conversion,
    })
}

/// The parts of `formats` between the commas that stand outside
/// parentheses: `number(minimumFractionDigits: 2), lowercase` is two.
fn top_level(formats: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while let Some(offset) = formats.get(at..).and_then(|rest| rest.find([',', '('])) {
        let found = after(at, offset);
        if byte(formats, found) == Some(b',') {
            parts.push(slice(formats, start..found));
            start = after(found, 1);
            at = start;
        } else {
            // A parenthesis that is not closed holds the rest.
            let Some(close) = closing(formats, after(found, 1), formats.len(), *b"()") else {
                break;
            };
            at = after(close, 1);
        }
    }
    parts.push(formats.get(start..).unwrap_or_default());
    parts
}

/// The nesting at `start`, `$t(key)` or `$t(key, options)`, which ends at
/// the `)` that closes its own `(`, before `to`.
fn nest(text: &str, start: usize, to: usize) -> Read<Placeholder> {
    let inside = after(start, 3);
    let Some(close) = closing(text, inside, to, *b"()") else {
        return refused(PlaceholderErrorKind::Unterminated, start..to);
    };
    let span = start..after(close, 1);
    let held = slice(text, inside..close);
    let (key, options) = held.split_once(',').unwrap_or((held, ""));
    let key = key.trim();
    if key.is_empty() {
        return refused(PlaceholderErrorKind::EmptyName, span);
    }
    Ok(Placeholder {
        span,
        kind: PlaceholderKind::Linked(key.to_owned()),
        format: options.trim().to_owned(),
        conversion: None,
    })
}

/// Whether vue-i18n takes it for space inside braces.
fn space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

/// Whether a vue-i18n name may start with it.
fn starts_name(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

/// Whether a vue-i18n name may hold it after its first character.
fn in_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'-')
}

/// What a vue-i18n placeholder between braces holds.
enum Braced {
    /// A literal, `{'text'}`, which writes its text.
    Literal(String),
    /// An argument.
    Argument(PlaceholderKind),
}

/// The placeholders of a vue-i18n message.
pub(super) fn vue_i18n(text: &str) -> Read<Vec<Placeholder>> {
    bounded(text)?;
    let mut found = Found::default();
    let mut at = 0;
    while let Some(next) = byte(text, at) {
        match next {
            b'{' | b'%' if next == b'{' || byte(text, after(at, 1)) == Some(b'{') => {
                let modulo = next == b'%';
                let open = if modulo { after(at, 1) } else { at };
                let (braced, end) = braces(text, at, open)?;
                if let Braced::Argument(kind) = braced {
                    found.push(Placeholder {
                        span: at..end,
                        kind,
                        format: if modulo { "%" } else { "" }.to_owned(),
                        conversion: None,
                    })?;
                }
                at = end;
            }
            b'}' => return refused(PlaceholderErrorKind::UnmatchedBrace, at..after(at, 1)),
            b'@' => match linked(text, at)? {
                Some(placeholder) => {
                    at = placeholder.span.end;
                    found.push(placeholder)?;
                }
                None => at = after(at, 1),
            },
            _ => at = char_end(text, at),
        }
    }
    Ok(found.placeholders)
}

/// What the braces whose `{` is at `open` hold, and where they end. A
/// refusal's place starts at `start`, where a `%` before the brace is.
fn braces(text: &str, start: usize, open: usize) -> Read<(Braced, usize)> {
    let unterminated = || refused(PlaceholderErrorKind::Unterminated, start..text.len());
    let bad = |at: usize| refused(PlaceholderErrorKind::BadName, start..char_end(text, at));
    let mut at = run(text, after(open, 1), space);
    let braced = match byte(text, at) {
        None => return unterminated(),
        Some(b'}') => {
            return refused(PlaceholderErrorKind::EmptyName, start..after(at, 1));
        }
        Some(b'\'') => {
            let (literal, end) = literal(text, start, at)?;
            at = end;
            Braced::Literal(literal)
        }
        Some(digit) if digit.is_ascii_digit() => {
            let end = run(text, at, |next| next.is_ascii_digit());
            let place = position(text, at..end, start..end)?;
            at = end;
            Braced::Argument(PlaceholderKind::Positional(place))
        }
        Some(first) if starts_name(first) => {
            let end = run(text, at, in_name);
            let name = slice(text, at..end).to_owned();
            at = end;
            Braced::Argument(PlaceholderKind::Named(name))
        }
        Some(_) => return bad(at),
    };
    at = run(text, at, space);
    match byte(text, at) {
        None => unterminated(),
        Some(b'}') => Ok((braced, after(at, 1))),
        Some(_) => bad(at),
    }
}

/// The text of the literal whose `'` is at `open`, and where its closing
/// `'` ends, as vue-i18n's tokenizer reads it: `\\` and `\'` write the
/// character after the `\`, `\uXXXX` and `\UXXXXXX` the character of their
/// hexadecimal digits, and a line feed or the end of the message before the
/// closing `'` leaves it unclosed. A refusal's place starts at `start`.
fn literal(text: &str, start: usize, open: usize) -> Read<(String, usize)> {
    let mut written = String::new();
    let mut at = after(open, 1);
    loop {
        let Some(character) = text.get(at..).and_then(|rest| rest.chars().next()) else {
            return refused(PlaceholderErrorKind::Unterminated, start..text.len());
        };
        let next = after(at, character.len_utf8());
        match character {
            '\'' => return Ok((written, next)),
            '\n' => return refused(PlaceholderErrorKind::Unterminated, start..at),
            '\\' => {
                let (escaped, end) = escape(text, at)?;
                written.push(escaped);
                at = end;
            }
            other => {
                written.push(other);
                at = next;
            }
        }
    }
}

/// The character the escape whose `\` is at `at` writes in a literal, and
/// where the escape ends.
fn escape(text: &str, at: usize) -> Read<(char, usize)> {
    let letter = after(at, 1);
    let digits = match byte(text, letter) {
        Some(escaped @ (b'\\' | b'\'')) => return Ok((char::from(escaped), after(letter, 1))),
        Some(b'u') => 4,
        Some(b'U') => 6,
        _ => {
            let end = char_end(text, letter);
            return refused(PlaceholderErrorKind::BadEscape, at..end);
        }
    };
    let from = after(letter, 1);
    let end = run(text, from, |next| next.is_ascii_hexdigit()).min(after(from, digits));
    let character = (end == after(from, digits))
        .then(|| u32::from_str_radix(slice(text, from..end), 16).ok())
        .flatten()
        .and_then(char::from_u32);
    character.map_or_else(
        || refused(PlaceholderErrorKind::BadEscape, at..end),
        |character| Ok((character, end)),
    )
}

/// The linked message at `start`, `@:key` or `@.modifier:key`, or `None`
/// where the `@` starts neither, and is text.
fn linked(text: &str, start: usize) -> Read<Option<Placeholder>> {
    let mut at = after(start, 1);
    let mut modifier = "";
    if byte(text, at) == Some(b'.') {
        let from = after(at, 1);
        let end = run(text, from, |next| {
            next.is_ascii_alphanumeric() || next == b'_'
        });
        if byte(text, end) != Some(b':') {
            return Ok(None);
        }
        if end == from {
            return refused(PlaceholderErrorKind::EmptyName, start..after(end, 1));
        }
        modifier = slice(text, from..end);
        at = end;
    }
    if byte(text, at) != Some(b':') {
        return Ok(None);
    }
    // vue-i18n's tokenizer passes over tabs after the `:`.
    let from = run(text, after(at, 1), |next| next == b'\t');
    let (key, end) = if byte(text, from) == Some(b'{') {
        match braces(text, start, from)? {
            (Braced::Literal(key), end) => (key, end),
            (Braced::Argument(_), end) => {
                return refused(PlaceholderErrorKind::BadName, start..end);
            }
        }
    } else {
        // As vue-i18n's tokenizer reads a key: up to a brace, an `@`, a
        // `|`, a parenthesis, a space, a tab or a line feed, which its
        // scanner also makes of a carriage return and a line feed, with a
        // full stop at its end.
        let rest = text.as_bytes().get(from..).unwrap_or_default();
        let length = rest
            .iter()
            .enumerate()
            .position(|(offset, next)| match next {
                b'{' | b'@' | b'|' | b'(' | b')' | b' ' | b'\t' | b'\n' => true,
                b'\r' => rest.get(after(offset, 1)) == Some(&b'\n'),
                _ => false,
            })
            .unwrap_or(rest.len());
        let end = after(from, length);
        (slice(text, from..end).to_owned(), end)
    };
    if key.is_empty() {
        return refused(PlaceholderErrorKind::EmptyName, start..end);
    }
    Ok(Some(Placeholder {
        span: start..end,
        kind: PlaceholderKind::Linked(key),
        format: modifier.to_owned(),
        conversion: None,
    }))
}
