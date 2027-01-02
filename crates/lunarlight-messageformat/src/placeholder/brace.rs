//! Python's `str.format`, read as `CPython` reads a format string.

use super::printf::Numbering;
use super::scan::{Found, Read, after, bounded, byte, char_end, closing, refused, slice};
use super::{MOST_PLACEHOLDERS, Placeholder, PlaceholderErrorKind, PlaceholderKind};
use crate::Span;

/// How deep a field may be: one in a format spec is read, one in its spec
/// is not, as Python's recursion depth of 2 allows.
const MOST_DEPTH: usize = 1;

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
                // Past the `]` that closes the key, or to the end of the
                // field's text where none does.
                Some(b'[') => {
                    at = text
                        .get(at..to)
                        .and_then(|rest| rest.find(']'))
                        .map_or(to, |offset| after(at, after(offset, 1)));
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
            // Python counts the braces of a spec, and reads the fields in
            // it after.
            let Some(spec_end) = closing(text, spec_start, to, *b"{}") else {
                return unterminated();
            };
            close = spec_end;
            let braces = slice(text, spec_start..spec_end).contains('{');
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
            if depth >= MOST_DEPTH {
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
        } else if let Some(place) = number(argument) {
            if place > MOST_PLACEHOLDERS {
                return refused(PlaceholderErrorKind::TooLarge, span.clone());
            }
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
            // Python refuses an empty key as it does an empty attribute.
            '[' => {
                let close = rest.find(']').filter(|close| *close > 1)?;
                rest.get(after(close, 1)..)?
            }
            _ => return None,
        };
    }
    Some(())
}

/// The first of each run of ten decimal digits Unicode 16 has, from `0`
/// to `9`, as `CPython` 3.14 takes them for a field's index.
const ZEROS: [u32; 76] = [
    0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
    0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90,
    0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
    0x104A0, 0x10D30, 0x10D40, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450, 0x114D0,
    0x11650, 0x116C0, 0x116D0, 0x116DA, 0x11730, 0x118E0, 0x11950, 0x11BF0, 0x11C50, 0x11D50,
    0x11DA0, 0x11F50, 0x16130, 0x16A60, 0x16AC0, 0x16B50, 0x16D70, 0x1CCF0, 0x1D7CE, 0x1D7D8,
    0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E5F1, 0x1E950, 0x1FBF0,
];

/// The number an argument's name of decimal digits alone is, of any
/// script, as `CPython` reads `{٣}` as `{3}`; past [`MOST_PLACEHOLDERS`]
/// it stays past it.
fn number(name: &str) -> Option<usize> {
    name.chars().try_fold(0_usize, |number, character| {
        let code = u32::from(character);
        let digit = ZEROS
            .iter()
            .find_map(|zero| code.checked_sub(*zero).filter(|digit| *digit < 10))?;
        let digit = usize::try_from(digit).ok()?;
        Some(number.saturating_mul(10).saturating_add(digit))
    })
}
