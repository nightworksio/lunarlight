//! What was said, as it leaves the program: JSON, written here because the
//! crate names no other.

use std::fmt::Write as _;

use crate::{Argument, Marking, Said, Whole};

/// The greatest whole number every reader of JSON holds exactly, 2^53 − 1.
pub(crate) const EXACT: u128 = 9_007_199_254_740_991;

impl Said<'_> {
    /// What was said as JSON on one line, for whoever reads the message:
    /// `{"id":"locale.tag.too_long","arguments":{"most":128}}`.
    ///
    /// It is the `message` a problem document and a line of a log hold
    /// beside the English, so that a client can say it in a language of its
    /// own. Each argument is written so that the message's catalog, which
    /// says what kind it is, reads it back:
    ///
    /// | Argument | Written as |
    /// |----------|------------|
    /// | a text, a phrase, a name | a string |
    /// | a whole number, a size in bytes | a number, or a string of its digits past 2^53 − 1 |
    /// | a decimal, an instant | a string, as it was written |
    /// | a length of time | a string, as ISO 8601 writes it in seconds, `PT1.5S` |
    /// | a list | an array of strings |
    /// | a message | an object like this one |
    /// | one that is private | `null`, whatever it is |
    #[must_use]
    pub fn json(&self) -> String {
        let mut written = String::new();
        self.write(&mut written);
        written
    }

    fn write(&self, into: &mut String) {
        into.push_str("{\"id\":");
        quote(self.id(), into);
        into.push_str(",\"arguments\":{");
        for (at, given) in self.arguments().iter().enumerate() {
            if at > 0 {
                into.push(',');
            }
            quote(given.name(), into);
            into.push(':');
            match given.marking() {
                Marking::Public => value(given.argument(), into),
                Marking::Private => into.push_str("null"),
            }
        }
        into.push_str("}}");
    }
}

fn value(argument: &Argument<'_>, into: &mut String) {
    match argument {
        Argument::Text(text) => quote(text, into),
        Argument::Phrase(phrase) => quote(phrase.as_str(), into),
        Argument::Whole(number) => whole(*number, into),
        Argument::Bytes(size) => whole(size.get().into(), into),
        Argument::Decimal(decimal) => quote(decimal.as_str(), into),
        Argument::Instant(instant) => quote(instant.as_str(), into),
        Argument::Lasting(lasting) => quote(&format!("PT{}S", lasting.seconds()), into),
        Argument::Name(name) => quote(name.as_str(), into),
        Argument::List(list) => {
            into.push('[');
            for (at, text) in list.texts().enumerate() {
                if at > 0 {
                    into.push(',');
                }
                quote(text, into);
            }
            into.push(']');
        }
        Argument::Said(said) => said.write(into),
        Argument::Withheld => into.push_str("null"),
    }
}

/// A number a double holds exactly as one, and any other as its digits: a
/// reader that takes numbers for doubles would read another number.
fn whole(number: Whole, into: &mut String) {
    let digits = number.to_string();
    if number.get().unsigned_abs() <= EXACT {
        into.push_str(&digits);
    } else {
        quote(&digits, into);
    }
}

/// `text` as a string of JSON, escaped where JSON asks for it and nowhere
/// else, as `JSON.stringify` escapes one.
fn quote(text: &str, into: &mut String) {
    into.push('"');
    for character in text.chars() {
        match character {
            '"' => into.push_str("\\\""),
            '\\' => into.push_str("\\\\"),
            '\u{8}' => into.push_str("\\b"),
            '\t' => into.push_str("\\t"),
            '\n' => into.push_str("\\n"),
            '\u{c}' => into.push_str("\\f"),
            '\r' => into.push_str("\\r"),
            '\0'..='\u{1f}' => {
                // Writing to a `String` cannot fail.
                let _ = write!(into, "\\u{:04x}", u32::from(character));
            }
            other => into.push(other),
        }
    }
    into.push('"');
}
