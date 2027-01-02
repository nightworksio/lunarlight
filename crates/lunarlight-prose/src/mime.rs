//! A media type, as RFC 6838 names one and RFC 9110 writes its parameters.

use crate::cursor::Cursor;

/// The top-level types IANA registers. A media type is told from a
/// relative path by its first part being one of these, so `text/plain` is
/// a media type and `src/main.rs` is a path.
pub(crate) const MIME_TYPES: [&str; 11] = [
    "application",
    "audio",
    "example",
    "font",
    "haptics",
    "image",
    "message",
    "model",
    "multipart",
    "text",
    "video",
];

/// The most characters of a subtype, as RFC 6838 bounds a name.
const MOST_SUBTYPE: usize = 127;

/// The marks RFC 6838 takes in a name beside letters and digits.
const NAME_MARKS: &[u8] = b"!#$&-^_.+";

/// The marks RFC 9110 takes in a token beside letters and digits.
const TOKEN_MARKS: &[u8] = b"!#$%&'*+-.^_`|~";

/// Whether `text` is a media type: `type/subtype`, with any parameters
/// after it, `text/html; charset=utf-8`.
///
/// The type is one of [`MIME_TYPES`] in any case, and either part may be
/// the `*` of a range, as `Accept` writes `image/*` and `*/*`.
pub(crate) fn is_mime(text: &str) -> bool {
    let Some((kind, rest)) = text.split_once('/') else {
        return false;
    };
    let any = kind == "*";
    let known = MIME_TYPES
        .iter()
        .any(|known| kind.eq_ignore_ascii_case(known));
    let mut cursor = Cursor::new(rest);
    let subtype = cursor.eat(b'*') || (known && is_name(&mut cursor));
    (any || known) && subtype && has_parameters(&mut cursor)
}

/// Passes over a subtype, and says whether one was there: a letter or a
/// digit, then letters, digits and the marks of a name.
fn is_name(cursor: &mut Cursor<'_>) -> bool {
    let starts = cursor
        .peek()
        .is_some_and(|first| first.is_ascii_alphanumeric());
    let length =
        cursor.eat_while(|byte| byte.is_ascii_alphanumeric() || NAME_MARKS.contains(&byte));
    starts && length <= MOST_SUBTYPE
}

/// Whether `byte` is a character of a token.
fn is_token(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || TOKEN_MARKS.contains(&byte)
}

/// Whether `byte` is a space or a tab, the white space a header takes
/// around a `;`.
fn is_blank(byte: u8) -> bool {
    byte == b' ' || byte == b'\t'
}

/// Passes over every parameter to the end, `; name=value`, and says
/// whether nothing else was there.
fn has_parameters(cursor: &mut Cursor<'_>) -> bool {
    loop {
        cursor.eat_while(is_blank);
        if cursor.done() {
            return true;
        }
        if !cursor.eat(b';') {
            return false;
        }
        cursor.eat_while(is_blank);
        if cursor.eat_while(is_token) == 0 || !cursor.eat(b'=') || !is_value(cursor) {
            return false;
        }
    }
}

/// Passes over a parameter's value, a token or a quoted string, and says
/// whether one was there.
fn is_value(cursor: &mut Cursor<'_>) -> bool {
    if !cursor.eat(b'"') {
        return cursor.eat_while(is_token) > 0;
    }
    let closed = quoted(cursor.rest());
    cursor.pass(closed.unwrap_or_default());
    closed.is_some()
}

/// How many of `bytes` a quoted string takes after the quote that opens
/// it, the quote that closes it among them, where one does.
///
/// A backslash takes the character after it as itself, a quote among them.
/// At the end of the text it takes nothing, and the string is not closed.
pub(crate) fn quoted(bytes: &[u8]) -> Option<usize> {
    let mut escaped = false;
    for (at, &byte) in bytes.iter().enumerate() {
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            return Some(at.saturating_add(1));
        }
    }
    None
}
