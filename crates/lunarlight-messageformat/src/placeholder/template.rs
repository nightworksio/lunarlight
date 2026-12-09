//! The syntaxes of braces: Mustache's and i18next's `{{name}}`, and
//! vue-i18n's `{name}`.

use super::scan::{Found, Read, after, bounded, byte, char_end, position, refused, run, slice};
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

/// The placeholders of an i18next message.
pub(super) fn i18next(text: &str) -> Read<Vec<Placeholder>> {
    bounded(text)?;
    let mut found = Found::default();
    let mut at = 0;
    loop {
        let rest = text.get(at..).unwrap_or_default();
        let value = rest.find("{{");
        let nesting = rest.find("$t(");
        let (offset, nested) = match (value, nesting) {
            (None, None) => break,
            (Some(value), Some(nesting)) if nesting < value => (nesting, true),
            (Some(value), _) => (value, false),
            (None, Some(nesting)) => (nesting, true),
        };
        let start = after(at, offset);
        let placeholder = if nested {
            nest(text, start)?
        } else {
            interpolation(text, start)?
        };
        // What a nesting's options hold is read after it, for the
        // placeholders written in them.
        at = if nested {
            after(start, 3)
        } else {
            placeholder.span.end
        };
        found.push(placeholder)?;
    }
    Ok(found.placeholders)
}

/// The value i18next writes at `start`: `{{name}}`, `{{- name}}` or
/// `{{name, format}}`.
fn interpolation(text: &str, start: usize) -> Read<Placeholder> {
    let inside = after(start, 2);
    let end = closed(text, inside, "}}").map_or_else(
        || refused(PlaceholderErrorKind::Unterminated, start..text.len()),
        Ok,
    )?;
    let span = start..end;
    let held = slice(text, inside..end.saturating_sub(2)).trim();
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
    let conversion = (!formats.is_empty()).then(|| {
        top_level(formats)
            .iter()
            .map(|format| format.split('(').next().unwrap_or_default().trim())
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
    let mut depth = 0_usize;
    let mut start = 0;
    for (at, character) in formats.char_indices() {
        match character {
            '(' => depth = after(depth, 1),
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(formats.get(start..at).unwrap_or_default());
                start = after(at, 1);
            }
            _ => {}
        }
    }
    parts.push(formats.get(start..).unwrap_or_default());
    parts
}

/// The nesting at `start`, `$t(key)` or `$t(key, options)`, which ends at
/// the `)` that closes its own `(`.
fn nest(text: &str, start: usize) -> Read<Placeholder> {
    let inside = after(start, 3);
    let mut depth = 1_usize;
    let mut end = None;
    for (offset, next) in text
        .as_bytes()
        .get(inside..)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        match next {
            b'(' => depth = after(depth, 1),
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end = Some(after(inside, offset));
                    break;
                }
            }
            _ => {}
        }
    }
    let Some(close) = end else {
        return refused(PlaceholderErrorKind::Unterminated, start..text.len());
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
            let Some((literal, end)) = literal(text, at) else {
                return unterminated();
            };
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
/// `'` ends. A `\` makes the character after it part of the text.
fn literal(text: &str, open: usize) -> Option<(String, usize)> {
    let mut written = String::new();
    let mut characters = text.get(after(open, 1)..)?.char_indices();
    while let Some((offset, character)) = characters.next() {
        match character {
            '\'' => return Some((written, after(open, after(offset, 2)))),
            '\\' => written.push(characters.next()?.1),
            other => written.push(other),
        }
    }
    None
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
    let from = after(at, 1);
    let (key, end) = if byte(text, from) == Some(b'{') {
        match braces(text, start, from)? {
            (Braced::Literal(key), end) => (key, end),
            (Braced::Argument(_), end) => {
                return refused(PlaceholderErrorKind::BadName, start..end);
            }
        }
    } else {
        let mut end = run(text, from, |next| {
            next.is_ascii_alphanumeric() || matches!(next, b'_' | b'-' | b'.')
        });
        // A full stop at the end ends the sentence, not the key.
        while end > from && byte(text, end.saturating_sub(1)) == Some(b'.') {
            end = end.saturating_sub(1);
        }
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
