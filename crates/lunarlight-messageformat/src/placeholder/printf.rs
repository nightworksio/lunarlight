//! The `printf` family: C's as GNU gettext reads it, Apple's, and Python's
//! `%` operator.

use super::scan::{Found, Read, after, bounded, byte, char_end, position, refused, run, slice};
use super::{Placeholder, PlaceholderErrorKind, PlaceholderKind};
use crate::Span;

/// Which `printf` a message is written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    /// C's, with the additions GNU gettext reads: glibc's `I` flag and
    /// `%m`, and the macros of `<inttypes.h>`.
    C,
    /// Foundation's: C's with `%@`, `q`, `D`, `U`, `O` and the variables of
    /// a `.stringsdict`.
    Apple,
    /// Python's `%` operator.
    Python,
}

impl Dialect {
    /// The flags a conversion may have.
    fn flags(self) -> &'static [u8] {
        match self {
            Self::C => b"'-+ #0I",
            Self::Apple => b"'-+ #0",
            Self::Python => b"#0- +",
        }
    }

    /// The conversions that take an argument.
    fn conversions(self) -> &'static [u8] {
        match self {
            Self::C => b"diouxXfFeEgGaAcspnCS",
            Self::Apple => b"diouxXfFeEgGaAcspnCS@DUO",
            Self::Python => b"diouxXeEfFgGcrsa",
        }
    }

    /// The place of the first argument: C counts from 1, Python from 0.
    fn first(self) -> usize {
        match self {
            Self::C | Self::Apple => 1,
            Self::Python => 0,
        }
    }
}

/// How the arguments of a message have been taken so far.
pub(super) struct Numbering {
    /// Some by their place, or by their key.
    named: bool,
    /// Some in their order.
    ordered: bool,
    /// The place of the next argument in order.
    next: usize,
}

impl Numbering {
    pub(super) fn new(first: usize) -> Self {
        Self {
            named: false,
            ordered: false,
            next: first,
        }
    }

    /// An argument taken by its place or its key, which may not stand beside
    /// one taken in order.
    pub(super) fn named(&mut self, span: &Span) -> Read<()> {
        if self.ordered {
            return refused(PlaceholderErrorKind::MixedArguments, span.clone());
        }
        self.named = true;
        Ok(())
    }

    /// The place of the argument taken in order, which may not stand beside
    /// one taken by its place or its key.
    pub(super) fn ordered(&mut self, span: &Span) -> Read<usize> {
        if self.named {
            return refused(PlaceholderErrorKind::MixedArguments, span.clone());
        }
        self.ordered = true;
        let place = self.next;
        self.next = after(place, 1);
        Ok(place)
    }
}

/// What a `%` starts.
enum Directive {
    /// Text, such as `%%`, which ends here.
    Literal(usize),
    /// A placeholder.
    Found(Placeholder),
}

/// The placeholders of `text`, written for `dialect`.
pub(super) fn read(text: &str, dialect: Dialect) -> Read<Vec<Placeholder>> {
    bounded(text)?;
    let mut found = Found::default();
    let mut numbering = Numbering::new(dialect.first());
    let mut at = 0;
    while let Some(offset) = text.get(at..).and_then(|rest| rest.find('%')) {
        let start = after(at, offset);
        let directive = match dialect {
            Dialect::Python => python(text, start, &mut numbering)?,
            Dialect::C | Dialect::Apple => c(text, start, dialect, &mut numbering)?,
        };
        at = match directive {
            Directive::Literal(end) => end,
            Directive::Found(placeholder) => {
                let end = placeholder.span.end;
                found.push(placeholder)?;
                end
            }
        };
    }
    Ok(found.placeholders)
}

/// The refusal of a directive at `start` that the message ends in.
fn unterminated<T>(text: &str, start: usize) -> Read<T> {
    refused(PlaceholderErrorKind::Unterminated, start..text.len())
}

/// The refusal of a directive at `start` whose last character, at `at`,
/// is no conversion.
fn unknown<T>(text: &str, start: usize, at: usize) -> Read<T> {
    refused(
        PlaceholderErrorKind::UnknownConversion,
        start..char_end(text, at),
    )
}

/// A star's argument: the next in order, or the one of its place.
type Star = Option<usize>;

/// The width or the precision at `at`: digits, or a star with or without a
/// place. Where it ends, and its star.
fn amount(text: &str, at: usize, start: usize, place: bool) -> Read<(usize, Option<Star>)> {
    if byte(text, at) != Some(b'*') {
        return Ok((run(text, at, |next| next.is_ascii_digit()), None));
    }
    let digits = after(at, 1);
    let end = run(text, digits, |next| next.is_ascii_digit());
    if !place || end == digits || byte(text, end) != Some(b'$') {
        return Ok((digits, Some(None)));
    }
    let span = start..after(end, 1);
    let number = position(text, digits..end, span.clone())?;
    if number == 0 {
        return refused(PlaceholderErrorKind::BadPosition, span);
    }
    Ok((after(end, 1), Some(Some(number))))
}

/// How a star is written in a conversion: `*` for the next argument, `*2$`
/// for the second.
fn star(star: Star) -> String {
    star.map_or_else(|| "*".to_owned(), |place| format!("*{place}$"))
}

/// The arguments the stars take, in their order, and then the value's: by
/// its place, or the next in order.
fn take(
    numbering: &mut Numbering,
    stars: &[Star],
    place: Option<usize>,
    span: &Span,
) -> Read<PlaceholderKind> {
    for star in stars {
        match star {
            Some(_) => numbering.named(span)?,
            None => {
                numbering.ordered(span)?;
            }
        }
    }
    match place {
        Some(place) => {
            numbering.named(span)?;
            Ok(PlaceholderKind::Positional(place))
        }
        None => numbering.ordered(span).map(PlaceholderKind::Next),
    }
}

/// A directive of C or Apple at `start`.
fn c(text: &str, start: usize, dialect: Dialect, numbering: &mut Numbering) -> Read<Directive> {
    let mut at = after(start, 1);
    if byte(text, at) == Some(b'%') {
        return Ok(Directive::Literal(after(at, 1)));
    }
    let digits = run(text, at, |next| next.is_ascii_digit());
    let mut place = None;
    if digits > at && byte(text, digits) == Some(b'$') {
        let span = start..after(digits, 1);
        let number = position(text, at..digits, span.clone())?;
        if number == 0 {
            return refused(PlaceholderErrorKind::BadPosition, span);
        }
        place = Some(number);
        at = after(digits, 1);
    }
    let format = at;
    if dialect == Dialect::Apple && text.get(at..).is_some_and(|rest| rest.starts_with("#@")) {
        return variable(text, start, format, place, numbering);
    }
    let flags = dialect.flags();
    at = run(text, at, |next| flags.contains(&next));
    let mut starred = Vec::new();
    let mut written = String::new();
    let (end, width) = amount(text, at, start, true)?;
    at = end;
    if let Some(width) = width {
        starred.push(width);
        written.push_str(&star(width));
    }
    if byte(text, at) == Some(b'.') {
        let (end, precision) = amount(text, after(at, 1), start, true)?;
        at = end;
        if let Some(precision) = precision {
            starred.push(precision);
            written.push('.');
            written.push_str(&star(precision));
        }
    }
    let size = size(text, at, dialect);
    at = after(at, size.len());
    let Some(conversion) = byte(text, at) else {
        return unterminated(text, start);
    };
    let end = after(at, 1);
    let letter = match conversion {
        b'%' => return Ok(Directive::Literal(end)),
        b'm' if dialect == Dialect::C => return Ok(Directive::Literal(end)),
        b'<' if dialect == Dialect::C => {
            return macro_(text, start, at, &written, place, &starred, numbering);
        }
        letter if dialect.conversions().contains(&letter) => letter,
        _ => return unknown(text, start, at),
    };
    let span = start..end;
    let kind = take(numbering, &starred, place, &span)?;
    written.push_str(&c_type(size, letter));
    Ok(Directive::Found(Placeholder {
        format: slice(text, format..end).to_owned(),
        span,
        kind,
        conversion: Some(written),
    }))
}

/// The size of a C or Apple conversion at `at`, as it is written.
fn size(text: &str, at: usize, dialect: Dialect) -> &str {
    let rest = text.get(at..).unwrap_or_default();
    let sizes: &[&str] = match dialect {
        Dialect::Apple => &["hh", "ll", "h", "l", "j", "z", "t", "L", "q"],
        Dialect::C | Dialect::Python => &["hh", "ll", "h", "l", "j", "z", "t", "L"],
    };
    sizes
        .iter()
        .find(|size| rest.starts_with(**size))
        .copied()
        .unwrap_or_default()
}

/// The type of a C or Apple value, as one `printf` spelling names it.
fn c_type(size: &str, conversion: u8) -> String {
    let letter = match conversion {
        b'd' | b'i' | b'D' => "d",
        b'o' | b'u' | b'x' | b'X' | b'U' | b'O' => "u",
        b'c' => "c",
        b's' => "s",
        b'p' => "p",
        b'n' => "n",
        b'@' => "@",
        b'C' => return "lc".to_owned(),
        b'S' => return "ls".to_owned(),
        // Every floating conversion, which is all that is left. An `l`
        // before one says nothing, as C 99 says.
        _ => return if size == "L" { "Lf" } else { "f" }.to_owned(),
    };
    let size = if size == "q" { "ll" } else { size };
    format!("{size}{letter}")
}

/// The ISO C 99 macro of `<inttypes.h>` whose `<` is at `at`, such as
/// `<PRId64>`, which gettext reads where a program writes `"%" PRId64`.
fn macro_(
    text: &str,
    start: usize,
    at: usize,
    prefix: &str,
    place: Option<usize>,
    taken: &[Star],
    numbering: &mut Numbering,
) -> Read<Directive> {
    let Some(length) = text.get(at..).and_then(|rest| rest.find('>')) else {
        return unterminated(text, start);
    };
    let end = after(at, after(length, 1));
    let name = slice(text, after(at, 1)..after(at, length));
    let Some(letter) = macro_type(name) else {
        return refused(PlaceholderErrorKind::UnknownConversion, start..end);
    };
    let span = start..end;
    let kind = take(numbering, taken, place, &span)?;
    let width = name.get(4..).unwrap_or_default();
    Ok(Directive::Found(Placeholder {
        format: slice(text, after(start, 1)..end).to_owned(),
        span,
        kind,
        conversion: Some(format!("{prefix}<PRI{letter}{width}>")),
    }))
}

/// The type a macro's name gives, `d` or `u`, where it is one of C's.
fn macro_type(name: &str) -> Option<char> {
    const WIDTHS: [&str; 14] = [
        "8", "16", "32", "64", "LEAST8", "LEAST16", "LEAST32", "LEAST64", "FAST8", "FAST16",
        "FAST32", "FAST64", "MAX", "PTR",
    ];
    let rest = name.strip_prefix("PRI")?;
    let mut characters = rest.chars();
    let letter = match characters.next()? {
        'd' | 'i' => 'd',
        'o' | 'u' | 'x' | 'X' => 'u',
        _ => return None,
    };
    WIDTHS.contains(&characters.as_str()).then_some(letter)
}

/// A variable of a `.stringsdict`'s format key, `%#@name@`, whose `#@` is
/// at `at`.
fn variable(
    text: &str,
    start: usize,
    at: usize,
    place: Option<usize>,
    numbering: &mut Numbering,
) -> Read<Directive> {
    let name = after(at, 2);
    let Some(length) = text.get(name..).and_then(|rest| rest.find('@')) else {
        return unterminated(text, start);
    };
    let end = after(name, after(length, 1));
    let span = start..end;
    if length == 0 {
        return refused(PlaceholderErrorKind::EmptyName, span);
    }
    let kind = take(numbering, &[], place, &span)?;
    let written = slice(text, at..end).to_owned();
    Ok(Directive::Found(Placeholder {
        span,
        kind,
        conversion: Some(written.clone()),
        format: written,
    }))
}

/// A directive of Python's `%` operator at `start`.
fn python(text: &str, start: usize, numbering: &mut Numbering) -> Read<Directive> {
    let mut at = after(start, 1);
    if byte(text, at) == Some(b'%') {
        return Ok(Directive::Literal(after(at, 1)));
    }
    let mut key = None;
    if byte(text, at) == Some(b'(') {
        let close = closing(text, at).map_or_else(|| unterminated(text, start), Ok)?;
        key = Some(slice(text, after(at, 1)..close).to_owned());
        at = after(close, 1);
    }
    let format = at;
    at = run(text, at, |next| Dialect::Python.flags().contains(&next));
    let mut starred = 0_usize;
    let mut written = String::new();
    let (end, width) = amount(text, at, start, false)?;
    at = end;
    if width.is_some() {
        starred = after(starred, 1);
        written.push('*');
    }
    if byte(text, at) == Some(b'.') {
        let (end, precision) = amount(text, after(at, 1), start, false)?;
        at = end;
        if precision.is_some() {
            starred = after(starred, 1);
            written.push_str(".*");
        }
    }
    if matches!(byte(text, at), Some(b'h' | b'l' | b'L')) {
        at = after(at, 1);
    }
    let Some(conversion) = byte(text, at) else {
        return unterminated(text, start);
    };
    if !Dialect::Python.conversions().contains(&conversion) {
        return unknown(text, start, at);
    }
    let end = after(at, 1);
    let span = start..end;
    let kind = match key {
        Some(key) => {
            if starred > 0 {
                return refused(PlaceholderErrorKind::MixedArguments, span);
            }
            numbering.named(&span)?;
            PlaceholderKind::Named(key)
        }
        None => take(numbering, &vec![None; starred], None, &span)?,
    };
    written.push_str(match conversion {
        b'd' | b'i' | b'o' | b'u' | b'x' | b'X' => "d",
        b'c' => "c",
        b's' | b'r' | b'a' => "s",
        _ => "f",
    });
    Ok(Directive::Found(Placeholder {
        format: slice(text, format..end).to_owned(),
        span,
        kind,
        conversion: Some(written),
    }))
}

/// The `)` that closes the `(` at `open`, with the parentheses between in
/// pairs, as Python reads a key.
fn closing(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (offset, next) in text.as_bytes().get(open..)?.iter().enumerate() {
        match next {
            b'(' => depth = after(depth, 1),
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(after(open, offset));
                }
            }
            _ => {}
        }
    }
    None
}
