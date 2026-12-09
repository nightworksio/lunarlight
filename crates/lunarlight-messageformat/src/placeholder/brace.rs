//! Python's `str.format`, read as `CPython` reads a format string.

use super::printf::Numbering;
use super::scan::{Found, Read, after, bounded, byte, char_end, position, refused, slice};
use super::{Placeholder, PlaceholderErrorKind, PlaceholderKind};
use crate::Span;

/// How deep a field may be: one in a format spec is read, one in its spec
/// is not, as Python's recursion depth of 2 allows.
const DEEPEST: usize = 1;

/// The placeholders of a format for `str.format`.
pub(super) fn read(text: &str) -> Read<Vec<Placeholder>> {
    bounded(text)?;
    let mut reading = Reading {
        text,
        found: Found::default(),
        numbering: Numbering::new(0),
    };
    reading.format(0, text.len(), 0)?;
    Ok(reading.found.placeholders)
}

struct Reading<'t> {
    text: &'t str,
    found: Found,
    numbering: Numbering,
}

impl<'t> Reading<'t> {
    /// Reads the bytes from `from` to `to` as a format string, `depth`
    /// fields deep.
    fn format(&mut self, from: usize, to: usize, depth: usize) -> Read<()> {
        let mut at = from;
        while at < to {
            match byte(self.text, at) {
                Some(brace @ (b'{' | b'}')) if byte(self.text, after(at, 1)) == Some(brace) => {
                    at = after(at, 2);
                }
                Some(b'}') => {
                    return refused(PlaceholderErrorKind::UnmatchedBrace, at..after(at, 1));
                }
                Some(b'{') => at = self.field(at, to, depth)?,
                _ => at = char_end(self.text, at),
            }
        }
        Ok(())
    }

    /// Reads the field whose `{` is at `start`, within `to`, and answers
    /// where it ends.
    fn field(&mut self, start: usize, to: usize, depth: usize) -> Read<usize> {
        let text = self.text;
        let unterminated = || refused(PlaceholderErrorKind::Unterminated, start..to);
        let name_start = after(start, 1);
        let mut at = name_start;
        let stop = loop {
            match byte(text, at).filter(|_| at < to) {
                None => return unterminated(),
                Some(b'{') => {
                    return refused(PlaceholderErrorKind::BadName, start..after(at, 1));
                }
                Some(b'[') => {
                    let close = text
                        .get(at..to)
                        .and_then(|rest| rest.find(']'))
                        .map_or(to, |offset| after(at, offset));
                    at = if close < to { after(close, 1) } else { to };
                }
                Some(stop @ (b'}' | b':' | b'!')) => break stop,
                Some(_) => at = char_end(text, at),
            }
        };
        let name_end = at;
        let mut conversion = None;
        let mut spec = None;
        // Where the `}` that closes the field is.
        let mut close = name_end;
        if stop == b'!' {
            at = after(at, 1);
            let Some(converted) = text.get(at..to).and_then(|rest| rest.chars().next()) else {
                return unterminated();
            };
            let converted_end = after(at, converted.len_utf8());
            at = converted_end;
            match byte(text, at).filter(|_| at < to) {
                // Python looks for the end of a spec, and finds none.
                None => return unterminated(),
                Some(b'}') => close = at,
                Some(b':') => spec = Some(after(at, 1)),
                Some(_) => {
                    return refused(
                        PlaceholderErrorKind::UnknownConversion,
                        start..char_end(text, at),
                    );
                }
            }
            if !matches!(converted, 'r' | 's' | 'a') {
                return refused(
                    PlaceholderErrorKind::UnknownConversion,
                    start..converted_end,
                );
            }
            conversion = Some(converted);
        } else if stop == b':' {
            spec = Some(after(at, 1));
        }
        let mut nested = None;
        if let Some(spec_start) = spec {
            let Some((spec_end, braces)) = spec_end(text, spec_start, to) else {
                return unterminated();
            };
            close = spec_end;
            nested = braces.then_some(spec_start..spec_end);
        }
        let end = after(close, 1);
        let span = start..end;
        let (argument, accessor) = self.argument(name_start..name_end, &span)?;
        let mut taken = accessor.to_owned();
        if let Some(converted) = conversion {
            taken.push('!');
            taken.push(converted);
        }
        let format = slice(text, name_end.saturating_sub(accessor.len())..close);
        self.found.push(Placeholder {
            span: span.clone(),
            kind: argument,
            format: format.to_owned(),
            conversion: (!taken.is_empty()).then_some(taken),
        })?;
        if let Some(nested) = nested {
            if depth >= DEEPEST {
                return refused(PlaceholderErrorKind::TooDeep, span);
            }
            self.format(nested.start, nested.end, after(depth, 1))?;
        }
        Ok(end)
    }

    /// The argument the field name at `name` refers to, and the attributes
    /// and items it takes of it, as they are written.
    fn argument(&mut self, name: Span, span: &Span) -> Read<(PlaceholderKind, &'t str)> {
        let text = self.text;
        let written = slice(text, name.clone());
        let length = written.find(['.', '[']).unwrap_or(written.len());
        let accessor = written.get(length..).unwrap_or_default();
        if accessed(accessor).is_none() {
            return refused(PlaceholderErrorKind::BadName, span.clone());
        }
        let argument = written.get(..length).unwrap_or_default();
        let kind = if argument.is_empty() {
            PlaceholderKind::Next(self.numbering.ordered(span)?)
        } else if argument.bytes().all(|digit| digit.is_ascii_digit()) {
            let place = position(text, name.start..after(name.start, length), span.clone())?;
            self.numbering.named(span)?;
            PlaceholderKind::Positional(place)
        } else {
            PlaceholderKind::Named(argument.to_owned())
        };
        Ok((kind, accessor))
    }
}

/// Whether the attributes and items a field takes of its argument are
/// written as Python reads them: `.name` with a name, `[key]`, and nothing
/// but another of either after a `]`.
fn accessed(accessor: &str) -> Option<()> {
    let mut rest = accessor;
    while let Some(first) = rest.chars().next() {
        rest = match first {
            '.' => {
                let after_dot = rest.get(1..)?;
                let length = after_dot.find(['.', '[']).unwrap_or(after_dot.len());
                if length == 0 {
                    return None;
                }
                after_dot.get(length..)?
            }
            '[' => {
                let close = rest.find(']')?;
                rest.get(after(close, 1)..)?
            }
            _ => return None,
        };
    }
    Some(())
}

/// Where the `}` that closes the spec from `from` is, within `to`, and
/// whether there are fields within it: Python counts its braces, and reads
/// the fields only after.
fn spec_end(text: &str, from: usize, to: usize) -> Option<(usize, bool)> {
    let mut count = 1_usize;
    let mut braces = false;
    let mut at = from;
    loop {
        match byte(text, at).filter(|_| at < to)? {
            b'{' => {
                braces = true;
                count = after(count, 1);
            }
            b'}' => {
                count = count.saturating_sub(1);
                if count == 0 {
                    return Some((at, braces));
                }
            }
            _ => {}
        }
        at = char_end(text, at);
    }
}
