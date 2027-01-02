//! The value a string or a bare value holds, read from how it is written
//! once the lexer has passed it.

use super::Scalar;
use crate::value::{Value, integer};

/// The value a string or a bare value `written` holds, as `kind` writes it.
pub(super) fn scalar(kind: Scalar, written: &str) -> Option<Value> {
    let between = |quotes: usize| {
        written
            .get(quotes..written.len().saturating_sub(quotes))
            .unwrap_or_default()
    };
    // A string of several lines leaves out a line end straight after its
    // opening quotes.
    let opened = |body: &'_ str| -> String {
        body.strip_prefix("\r\n")
            .or_else(|| body.strip_prefix('\n'))
            .unwrap_or(body)
            .to_owned()
    };
    Some(match kind {
        Scalar::Basic => Value::Text(crate::unescaped(between(1))),
        Scalar::MultiBasic => Value::Text(crate::unescaped(&joined(&opened(between(3))))),
        Scalar::Literal => Value::Text(between(1).to_owned()),
        Scalar::MultiLiteral => Value::Text(opened(between(3))),
        Scalar::Bare => return bare(written),
    })
}

/// The value the bare value `word` holds, where it is a boolean or an
/// integer within 64 bits, as [`Toml::get`](crate::Toml::get) reads one.
/// Nothing for any other word, a float and a date among them.
///
/// A caller that sets a value it holds as text asks this first, so that
/// an integer written over an integer stays one.
///
/// ```
/// use lunarlight_toml::{Value, bare};
///
/// assert_eq!(bare("0x1F"), Some(Value::Integer(31)));
/// assert_eq!(bare("true"), Some(Value::Bool(true)));
/// assert_eq!(bare("1.5"), None);
/// ```
#[must_use]
pub fn bare(word: &str) -> Option<Value> {
    match word {
        "true" => Some(Value::Bool(true)),
        "false" => Some(Value::Bool(false)),
        word => integer(word).map(Value::Integer),
    }
}

/// The text of a basic string of several lines with each `\` that ends a
/// line taken out, with the white space and the line ends after it: an
/// escaped `\` is passed whole, so the `\` after it is no line's end.
fn joined(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut characters = body.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        // The body ends before its closing quotes, which a `\` would escape,
        // so a `\` is followed by a character of it.
        match characters.next_if(|next| !matches!(next, ' ' | '\t' | '\r' | '\n')) {
            Some(next) => {
                out.push('\\');
                out.push(next);
            }
            None => {
                while characters
                    .next_if(|next| matches!(next, ' ' | '\t' | '\r' | '\n'))
                    .is_some()
                {}
            }
        }
    }
    out
}
