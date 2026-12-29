//! The sentences that join what a crate said to why it was said, or to the
//! place it is about.
//!
//! Many crates say a refusal and then its reason, or a fault and then where
//! it is. Each sentence is said here once, so it is put into each language
//! one way, whichever crate joined the two.

use crate::{Message, Says, Whole, messages};

/// `what: reason`, both public: what was refused, and why.
#[must_use]
pub fn because<'m>(what: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    messages::joined_because(what, reason)
}

/// `what: reason`, where the reason may name what the reader is not shown,
/// such as a key's own words: it leaves the program withheld.
#[must_use]
pub fn because_withheld<'m>(what: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    messages::joined_because_withheld(what, reason)
}

/// `what: reason`, where the reason is the words of another program, such as
/// an HTTP client, in English: they are no sentence of ours, and are withheld.
#[must_use]
pub fn because_words<'m>(what: &'m dyn Says, reason: &'m str) -> Message<'m> {
    messages::joined_because_words(what, reason)
}

/// `what, at byte at`: a fault and the byte it is at, counted from 0.
#[must_use]
pub fn at_byte(what: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    messages::joined_at_byte(what, at)
}

/// `line line, column column: what`: a fault and where in a file it is, each
/// counted from 1.
#[must_use]
pub fn at_line(line: impl Into<Whole>, column: impl Into<Whole>, what: &dyn Says) -> Message<'_> {
    messages::joined_at_line(line, column, what)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_joined_to_why_or_to_where_in_these_words() {
        let what = Message::plain("acme.shut", "it is shut");
        let reason = Message::plain("acme.late", "it is late");
        for (message, json) in [
            (
                because(&what, &reason),
                r#"{"id":"said.joined.because","arguments":{"what":{"id":"acme.shut","arguments":{}},"reason":{"id":"acme.late","arguments":{}}}}"#,
            ),
            (
                because_withheld(&what, &reason),
                r#"{"id":"said.joined.because_withheld","arguments":{"what":{"id":"acme.shut","arguments":{}},"reason":null}}"#,
            ),
            (
                because_words(&what, "it is late"),
                r#"{"id":"said.joined.because_words","arguments":{"what":{"id":"acme.shut","arguments":{}},"reason":null}}"#,
            ),
        ] {
            assert_eq!(message.to_string(), "it is shut: it is late");
            assert_eq!(message.said().json(), json);
        }
        let at = at_byte(&what, 7_u8);
        assert_eq!(at.to_string(), "it is shut, at byte 7");
        assert_eq!(
            at.said().json(),
            r#"{"id":"said.joined.at_byte","arguments":{"what":{"id":"acme.shut","arguments":{}},"at":7}}"#
        );
        let at = at_line(3_u8, 12_u8, &what);
        assert_eq!(at.to_string(), "line 3, column 12: it is shut");
        assert_eq!(
            at.said().json(),
            r#"{"id":"said.joined.at_line","arguments":{"line":3,"column":12,"what":{"id":"acme.shut","arguments":{}}}}"#
        );
    }
}
