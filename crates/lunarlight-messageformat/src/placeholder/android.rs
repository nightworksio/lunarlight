//! Android's string resources: the resource compiler's escapes and quotes,
//! where the text still has them, then Java's `Formatter`.

use super::scan::{Found, Read, after, bounded, refused};
use super::{MOST_PLACEHOLDERS, Placeholder, PlaceholderErrorKind, PlaceholderKind};

/// A character of the string the resource compiler makes, and the bytes it
/// is written with in the text that is read: the resource, or that string.
#[derive(Debug, Clone, Copy)]
struct Written {
    character: char,
    start: usize,
    end: usize,
}

/// The characters of the string the resource compiler makes of `text`, each
/// with the bytes it is written with.
///
/// A `\` and the character after it are that character, but `\n` and `\t`,
/// which are a line feed and a tab, and `\uXXXX`, which is the character of
/// those four hexadecimal digits. A `\` that ends the text is nothing. A `"`
/// that is not escaped opens or closes a quote and is no character, and
/// outside a quote a run of white space is one space.
fn unescaped(text: &str) -> Read<Vec<Written>> {
    let mut written = Vec::new();
    let mut quoted = false;
    let mut characters = text.char_indices().peekable();
    while let Some((start, character)) = characters.next() {
        let end = after(start, character.len_utf8());
        let (character, end) = match character {
            '\\' => match characters.next() {
                None => break,
                Some((_, 'u')) => hexadecimal(start, &mut characters)?,
                Some((at, escaped)) => {
                    let end = after(at, escaped.len_utf8());
                    match escaped {
                        'n' => ('\n', end),
                        't' => ('\t', end),
                        other => (other, end),
                    }
                }
            },
            '"' => {
                quoted = !quoted;
                continue;
            }
            ' ' | '\t' | '\n' | '\r' if !quoted => {
                let mut end = end;
                while let Some((at, next)) =
                    characters.next_if(|(_, next)| matches!(next, ' ' | '\t' | '\n' | '\r'))
                {
                    end = after(at, next.len_utf8());
                }
                (' ', end)
            }
            other => (other, end),
        };
        written.push(Written {
            character,
            start,
            end,
        });
    }
    Ok(written)
}

/// The character of the four hexadecimal digits after the `\u` at `start`,
/// and where they end.
fn hexadecimal(
    start: usize,
    characters: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
) -> Read<(char, usize)> {
    let mut value = 0_u32;
    let mut end = after(start, 2);
    for _ in 0..4 {
        let Some((at, digit)) = characters.next_if(|(_, next)| next.is_ascii_hexdigit()) else {
            let width = characters.peek().map_or(0, |(_, next)| next.len_utf8());
            return refused(PlaceholderErrorKind::BadEscape, start..after(end, width));
        };
        // Four hexadecimal digits are at most 0xFFFF, so neither overflows.
        value = value
            .saturating_mul(16)
            .saturating_add(digit.to_digit(16).unwrap_or_default());
        end = after(at, 1);
    }
    char::from_u32(value).map_or_else(
        || refused(PlaceholderErrorKind::BadEscape, start..end),
        |character| Ok((character, end)),
    )
}

/// The characters of `text`, each written as itself.
fn plain(text: &str) -> Vec<Written> {
    text.char_indices()
        .map(|(start, character)| Written {
            character,
            start,
            end: after(start, character.len_utf8()),
        })
        .collect()
}

/// The placeholders of an Android string resource.
pub(super) fn resource(text: &str) -> Read<Vec<Placeholder>> {
    bounded(text)?;
    read(text, &unescaped(text)?)
}

/// The placeholders of the string the resource compiler makes of one.
pub(super) fn compiled(text: &str) -> Read<Vec<Placeholder>> {
    bounded(text)?;
    read(text, &plain(text))
}

/// The placeholders of `text`, whose characters are `written`.
fn read(text: &str, written: &[Written]) -> Read<Vec<Placeholder>> {
    let mut found = Found::default();
    // Java counts the arguments taken in order apart from those taken by
    // their place, from 1.
    let mut next = 1_usize;
    let mut at = 0_usize;
    while let Some(offset) = written
        .get(at..)
        .and_then(|rest| rest.iter().position(|next| next.character == '%'))
    {
        let start = after(at, offset);
        at = match directive(text, written, start, &mut next)? {
            Directive::Literal(end) => end,
            Directive::Found(placeholder, end) => {
                found.push(placeholder)?;
                end
            }
        };
    }
    let placeholders = found.placeholders;
    if placeholders.len() > 1 {
        let next = placeholders
            .iter()
            .find(|placeholder| matches!(placeholder.kind, PlaceholderKind::Next(_)));
        if let Some(next) = next {
            return refused(PlaceholderErrorKind::NotPositional, next.span.clone());
        }
    }
    Ok(placeholders)
}

/// What a `%` starts, and the character it ends before.
enum Directive {
    /// Text, such as `%%`.
    Literal(usize),
    /// A placeholder.
    Found(Placeholder, usize),
}

/// What a Java conversion is, with the characters it is written with past
/// its letter.
enum Conversion {
    /// Text: `%%` and `%n`.
    Literal,
    /// A placeholder, with the type its argument is taken as.
    Taken(&'static str, usize),
    /// No conversion Java has.
    Unknown(usize),
    /// A date's conversion with no field after it.
    Unterminated,
}

/// What the conversion `letter` is, with the character `following` it,
/// which a date's conversion takes as its field.
fn conversion(letter: char, following: Option<char>) -> Conversion {
    match letter {
        '%' | 'n' => Conversion::Literal,
        't' | 'T' => match following {
            None => Conversion::Unterminated,
            Some(field) if "HIklMSLNpzZsQBbhAaCYyjmdeRTrDFc".contains(field) => {
                Conversion::Taken("t", 1)
            }
            Some(_) => Conversion::Unknown(1),
        },
        'b' | 'B' => Conversion::Taken("b", 0),
        'h' | 'H' => Conversion::Taken("h", 0),
        's' | 'S' => Conversion::Taken("s", 0),
        'c' | 'C' => Conversion::Taken("c", 0),
        'd' | 'o' | 'x' | 'X' => Conversion::Taken("d", 0),
        'e' | 'E' | 'f' | 'g' | 'G' | 'a' | 'A' => Conversion::Taken("f", 0),
        _ => Conversion::Unknown(0),
    }
}

/// What the `%` that is character `start` of `written` starts. `next` is
/// the place of the next argument taken in order.
fn directive(text: &str, written: &[Written], start: usize, next: &mut usize) -> Read<Directive> {
    let character = |at: usize| written.get(at).map(|next| next.character);
    let bytes = |from: usize, to: usize| {
        let start = written.get(from).map_or(text.len(), |first| first.start);
        let end = to
            .checked_sub(1)
            .and_then(|last| written.get(last))
            .map_or(start, |last| last.end);
        start..end
    };
    let digits = |from: usize| {
        let rest = written.get(from..).unwrap_or_default();
        after(
            from,
            rest.iter()
                .take_while(|next| next.character.is_ascii_digit())
                .count(),
        )
    };
    let first = after(start, 1);
    let mut at = first;
    let end_of_digits = digits(at);
    let mut place = None;
    if end_of_digits > at && character(end_of_digits) == Some('$') {
        let span = bytes(start, after(end_of_digits, 1));
        let number: String = written
            .get(at..end_of_digits)
            .unwrap_or_default()
            .iter()
            .map(|next| next.character)
            .collect();
        let number = number
            .parse::<usize>()
            .ok()
            .filter(|number| *number <= MOST_PLACEHOLDERS)
            .map_or_else(|| refused(PlaceholderErrorKind::TooLarge, span.clone()), Ok)?;
        if number == 0 {
            return refused(PlaceholderErrorKind::BadPosition, span);
        }
        place = Some(number);
        at = after(end_of_digits, 1);
    }
    let format = at;
    while let Some(flag) = character(at).filter(|next| "-#+ 0,(<".contains(*next)) {
        if flag == '<' {
            return refused(
                PlaceholderErrorKind::NotPositional,
                bytes(start, after(at, 1)),
            );
        }
        at = after(at, 1);
    }
    at = digits(at);
    if character(at) == Some('.')
        && character(after(at, 1)).is_some_and(|next| next.is_ascii_digit())
    {
        at = digits(after(at, 1));
    }
    let unterminated = || {
        refused(
            PlaceholderErrorKind::Unterminated,
            bytes(start, written.len()),
        )
    };
    let Some(letter) = character(at) else {
        return unterminated();
    };
    let end = after(at, 1);
    let (kind, end) = match conversion(letter, character(end)) {
        Conversion::Literal => return Ok(Directive::Literal(end)),
        Conversion::Taken(kind, past) => (kind, after(end, past)),
        Conversion::Unknown(past) => {
            let span = bytes(start, after(end, past));
            return refused(PlaceholderErrorKind::UnknownConversion, span);
        }
        Conversion::Unterminated => return unterminated(),
    };
    let span = bytes(start, end);
    let refers = if let Some(place) = place {
        PlaceholderKind::Positional(place)
    } else {
        let place = *next;
        *next = after(place, 1);
        PlaceholderKind::Next(place)
    };
    // As the text writes it, so that a placeholder read from its own
    // bytes, where a quote or a run of spaces is read another way, has the
    // same format.
    let format = bytes(format, end);
    let format = text.get(format).unwrap_or_default().to_owned();
    let placeholder = Placeholder {
        span,
        kind: refers,
        format,
        conversion: Some(kind.to_owned()),
    };
    Ok(Directive::Found(placeholder, end))
}
