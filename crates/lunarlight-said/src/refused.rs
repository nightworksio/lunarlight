//! The refusals every reader of a text gives, and the one of whatever makes
//! something of random bytes.
//!
//! A reader of settings, of a feed or of JSON refuses a text for the same few
//! reasons, and a session, a token and a request are all made of random
//! bytes. Each is said here once, so it is put into each language one way,
//! whichever crate refused.

use crate::{Message, Says, Sentence, Whole, messages};

/// That a file is longer than the `limit` in bytes a reader takes.
#[must_use]
pub fn file_too_long(limit: impl Into<Whole>) -> Sentence<'static> {
    messages::refused_file_too_long(limit)
}

/// That a text is longer than the `limit` in bytes a reader takes.
#[must_use]
pub fn text_too_long(limit: impl Into<Whole>) -> Sentence<'static> {
    messages::refused_text_too_long(limit)
}

/// That a file is larger than a reader takes, where the bound is not said.
#[must_use]
pub const fn file_too_large() -> Sentence<'static> {
    messages::refused_file_too_large()
}

/// That a text's parts stand within each other deeper than `limit`.
#[must_use]
pub fn too_deep(limit: impl Into<Whole>) -> Sentence<'static> {
    messages::refused_too_deep(limit)
}

/// That a text is not UTF-8.
#[must_use]
pub const fn not_utf8() -> Sentence<'static> {
    messages::refused_not_utf8()
}

/// That no random bytes could be drawn.
#[must_use]
pub const fn unrandom() -> Sentence<'static> {
    messages::refused_unrandom()
}

/// That no random bytes could be drawn, and why, which is withheld: the
/// source of them may name the machine.
#[must_use]
pub fn unrandom_because(reason: &dyn Says) -> Message<'_> {
    messages::unrandom_because(reason)
}

/// That no random bytes could be drawn, and what their source threw, in
/// English: no sentence of ours, and withheld.
#[must_use]
pub fn unrandom_thrown(reason: &str) -> Message<'_> {
    messages::unrandom_thrown(reason)
}

/// That the host gave no random bytes.
#[must_use]
pub const fn host_unrandom() -> Sentence<'static> {
    messages::refused_host_unrandom()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_refuses_in_these_words() {
        for (sentence, id, english) in [
            (
                file_too_long(1_u8),
                "file_too_long",
                "the file is longer than 1 byte",
            ),
            (
                file_too_long(2_u8),
                "file_too_long",
                "the file is longer than 2 bytes",
            ),
            (
                text_too_long(1_u8),
                "text_too_long",
                "the text is longer than 1 byte",
            ),
            (
                text_too_long(2_u8),
                "text_too_long",
                "the text is longer than 2 bytes",
            ),
            (
                file_too_large(),
                "file_too_large",
                "the file is larger than is read",
            ),
            (too_deep(64_u8), "too_deep", "the text nests deeper than 64"),
            (not_utf8(), "not_utf8", "the text is not UTF-8"),
            (unrandom(), "unrandom", "no random bytes could be drawn"),
            (
                host_unrandom(),
                "host_unrandom",
                "the host gave no random bytes",
            ),
        ] {
            assert_eq!(sentence.said().id(), format!("said.refused.{id}"));
            assert_eq!(sentence.to_string(), english);
        }
    }

    #[test]
    fn what_the_source_of_random_bytes_said_is_withheld() {
        let empty = Message::plain("acme.empty", "the pool is empty");
        let because = unrandom_because(&empty);
        assert_eq!(
            because.to_string(),
            "no random bytes could be drawn: the pool is empty"
        );
        assert_eq!(
            because.said().json(),
            r#"{"id":"said.unrandom.because","arguments":{"reason":null}}"#
        );
        let thrown = unrandom_thrown("the pool is empty");
        assert_eq!(
            thrown.to_string(),
            "no random bytes could be drawn: the pool is empty"
        );
        assert_eq!(
            thrown.said().json(),
            r#"{"id":"said.unrandom.thrown","arguments":{"reason":null}}"#
        );
    }
}
