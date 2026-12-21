//! PHP's quoted strings: what one says, as PHP reads it, and how a text is
//! written as one.
//!
//! A string in single quotes says what is between them, but for `\'` and
//! `\\`. One in double quotes has PHP's escapes, and works out a variable
//! or the code after `{$` or `${`: such a string says what the program
//! makes of it when it runs, which no reader knows, so it says nothing
//! here. Neither does one whose escapes make bytes that are not UTF-8.

/// The quotes a string is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Quote {
    Single,
    Double,
}

impl Quote {
    const fn byte(self) -> u8 {
        match self {
            Self::Single => b'\'',
            Self::Double => b'"',
        }
    }
}

/// One character, or one escape, of what a string writes between its
/// quotes, and what it says: the bytes it is written in, from the first
/// byte after the opening quote.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    end: usize,
    said: Vec<u8>,
}

/// The quotes of the string `written`, a `b` before them or not, and the
/// pieces of what is between them. Nothing where it is no string in
/// quotes, or where PHP works out a part of it.
fn pieces(written: &str) -> Option<(Quote, usize, Vec<Piece>)> {
    let skip = usize::from(written.starts_with(['b', 'B']));
    let rest = written.get(skip..)?;
    let quote = match rest.as_bytes().first() {
        Some(b'\'') => Quote::Single,
        Some(b'"') => Quote::Double,
        _ => return None,
    };
    let inside = rest.get(1..)?.strip_suffix(char::from(quote.byte()))?;
    let bytes = inside.as_bytes();
    let mut pieces = Vec::new();
    let mut at = 0;
    // Each piece is a byte or more, so there are no more pieces than bytes.
    for _ in 0..bytes.len() {
        let Some(&byte) = bytes.get(at) else {
            break;
        };
        let next = bytes.get(at.saturating_add(1)).copied();
        let (length, said) = match (quote, byte) {
            (_, b'\\') if next.is_none() => return None,
            (Quote::Single, b'\\') if matches!(next, Some(b'\\' | b'\'')) => {
                (2, next.into_iter().collect())
            }
            (Quote::Double, b'\\') => escape(bytes.get(at..)?)?,
            (Quote::Double, b'$') if next.is_some_and(|next| next == b'{' || named(next)) => {
                return None;
            }
            (Quote::Double, b'{') if next == Some(b'$') => return None,
            (_, byte) if byte == quote.byte() => return None,
            _ => {
                let length = utf8_length(byte);
                (length, bytes.get(at..at.saturating_add(length))?.to_vec())
            }
        };
        at = at.saturating_add(length);
        pieces.push(Piece { end: at, said });
    }
    Some((quote, skip.saturating_add(1), pieces))
}

/// What the string `written` says, with its quotes, or nothing where PHP
/// works out a part of it or it says bytes that are not UTF-8.
pub(super) fn said(written: &str) -> Option<(Quote, String)> {
    let (quote, _, pieces) = pieces(written)?;
    let bytes: Vec<u8> = pieces.into_iter().flat_map(|piece| piece.said).collect();
    Some((quote, String::from_utf8(bytes).ok()?))
}

/// Whether PHP's `$` before `byte` in double quotes starts a variable.
const fn named(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80
}

/// How many bytes the character whose first byte is `byte` is.
const fn utf8_length(byte: u8) -> usize {
    match byte {
        0xf0.. => 4,
        0xe0.. => 3,
        0xc0.. => 2,
        _ => 1,
    }
}

/// The escape that starts `escape`, a backslash, in double quotes: how
/// many bytes it is and what it says. A backslash that starts no escape is
/// itself. Nothing for a `\u{…}` that names no character PHP writes.
fn escape(escape: &[u8]) -> Option<(usize, Vec<u8>)> {
    let next = *escape.get(1)?;
    let simple = match next {
        b'n' => Some(b'\n'),
        b't' => Some(b'\t'),
        b'r' => Some(b'\r'),
        b'v' => Some(0x0b),
        b'e' => Some(0x1b),
        b'f' => Some(0x0c),
        b'\\' | b'$' | b'"' => Some(next),
        _ => None,
    };
    if let Some(byte) = simple {
        return Some((2, vec![byte]));
    }
    let digits = |from: usize, most: usize, radix: u32| {
        let rest = escape.get(from..).unwrap_or_default();
        let count = rest
            .iter()
            .take(most)
            .take_while(|byte| char::from(**byte).is_digit(radix))
            .count();
        let written = std::str::from_utf8(rest.get(..count)?).ok()?;
        Some((count, u32::from_str_radix(written, radix).ok()?))
    };
    // PHP keeps the last byte of an octal escape past `\377`.
    if let Some((count, value)) = digits(1, 3, 8) {
        return Some((count.saturating_add(1), vec![value.to_le_bytes()[0]]));
    }
    if next == b'x'
        && let Some((count, value)) = digits(2, 2, 16)
    {
        return Some((count.saturating_add(2), vec![value.to_le_bytes()[0]]));
    }
    if next == b'u' && escape.get(2) == Some(&b'{') {
        let (count, value) = digits(3, usize::MAX, 16)?;
        let close = count.saturating_add(3);
        if escape.get(close) != Some(&b'}') {
            return None;
        }
        let character = char::from_u32(value)?;
        return Some((close.saturating_add(1), character.to_string().into_bytes()));
    }
    Some((1, vec![b'\\']))
}

/// `text` between the quotes of `quote`, escaped as PHP reads it back.
pub(super) fn escaped(text: &str, quote: Quote) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match (quote, character) {
            (Quote::Single, '\\' | '\'') | (Quote::Double, '\\' | '"' | '$') => {
                escaped.push('\\');
                escaped.push(character);
            }
            (Quote::Double, '\n') => escaped.push_str("\\n"),
            (Quote::Double, '\r') => escaped.push_str("\\r"),
            (Quote::Double, '\t') => escaped.push_str("\\t"),
            (Quote::Double, character) if character.is_control() => {
                escaped.extend(character.escape_unicode());
            }
            _ => escaped.push(character),
        }
    }
    escaped
}

/// `text` in the quotes of `quote`.
pub(super) fn quoted(text: &str, quote: Quote) -> String {
    let mark = char::from(quote.byte());
    format!("{mark}{}{mark}", escaped(text, quote))
}

/// The string `written` changed to say `new`, in its own quotes. What it
/// writes at its start and its end that says what `new` starts and ends
/// with is kept as it is written, escapes and all, and what is between is
/// written again.
pub(super) fn changed(written: &str, new: &str) -> Option<String> {
    let (quote, opening, pieces) = pieces(written)?;
    let body = written.get(opening..written.len().saturating_sub(1))?;
    let new = new.as_bytes();
    // The most pieces at the start, and then at the end, that say what
    // `new` does there.
    let (mut head, mut said) = (0_usize, 0_usize);
    for piece in &pieces {
        let next = said.saturating_add(piece.said.len());
        if new.get(said..next) != Some(&piece.said[..]) {
            break;
        }
        (head, said) = (piece.end, next);
    }
    let kept = pieces.iter().take_while(|piece| piece.end <= head).count();
    let (mut tail, mut unsaid) = (body.len(), new.len());
    for (index, piece) in pieces.iter().enumerate().skip(kept).rev() {
        let next = unsaid
            .checked_sub(piece.said.len())
            .filter(|next| *next >= said);
        if next.and_then(|next| new.get(next..unsaid)) != Some(&piece.said[..]) {
            break;
        }
        tail = index
            .checked_sub(1)
            .and_then(|before| pieces.get(before))
            .map_or(0, |before| before.end);
        unsaid = next.unwrap_or(unsaid);
    }
    let middle = std::str::from_utf8(new.get(said..unsaid)?).ok()?;
    let mark = char::from(quote.byte());
    let made = format!(
        "{}{}{}{}{mark}",
        written.get(..opening)?,
        body.get(..head)?,
        escaped(middle, quote),
        body.get(tail.max(head)..)?,
    );
    // A piece kept beside what is written again may be read with it, as a
    // `$` before a letter is: then the whole of it is written again.
    let reads = self::said(&made).is_some_and(|(_, said)| said.as_bytes() == new);
    Some(if reads {
        made
    } else {
        format!(
            "{}{}",
            written.get(..opening.saturating_sub(1))?,
            quoted(std::str::from_utf8(new).ok()?, quote)
        )
    })
}

#[cfg(test)]
mod tests;
