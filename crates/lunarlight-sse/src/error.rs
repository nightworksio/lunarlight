//! Why a stream was not read on, or an event not written.

use std::fmt;

/// Why a stream was not read on, or an event not written.
///
/// Each holds numbers and nothing of the stream, so any of them may be
/// printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// A line of the stream is longer than `limit` bytes, its end not
    /// counted. It is refused as soon as it passes the limit, whether or not
    /// its end has arrived.
    LineTooLong {
        /// The most bytes a line may have.
        limit: usize,
    },
    /// An event's data, its lines joined, is longer than `limit` bytes.
    EventTooLarge {
        /// The most bytes an event's data may have.
        limit: usize,
    },
    /// The line being read and the event being gathered hold more than
    /// `limit` bytes between them.
    HeldTooMuch {
        /// The most bytes held at once.
        limit: usize,
    },
    /// An id to be written holds a line break, which would end its line and
    /// start another field.
    IdBreaksLine,
    /// An id to be written holds NUL, which a reader ignores the whole id
    /// for, so the id would be lost rather than sent.
    IdHoldsNull,
    /// An id to resume from cannot be sent back in a `Last-Event-ID`
    /// header, as http's rule of a header's value says: it holds a control
    /// character, a space or a tab at either end, or a character past
    /// ASCII, which a client refuses, trims or sends as other bytes.
    IdUnsendable,
    /// An event name to be written holds a line break, which would end its
    /// line and start another field.
    NameBreaksLine,
    /// A `retry` to be written is longer than [`crate::MOST_RETRY`]
    /// milliseconds, which a reader here ignores.
    RetryTooLong,
}

impl Error {
    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::LineTooLong { .. } => "line_too_long",
            Self::EventTooLarge { .. } => "event_too_large",
            Self::HeldTooMuch { .. } => "held_too_much",
            Self::IdBreaksLine => "id_breaks_line",
            Self::IdHoldsNull => "id_holds_null",
            Self::IdUnsendable => "id_unsendable",
            Self::NameBreaksLine => "name_breaks_line",
            Self::RetryTooLong => "retry_too_long",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LineTooLong { limit: 1 } => {
                f.write_str("the stream has a line longer than 1 byte")
            }
            Self::LineTooLong { limit } => {
                write!(f, "the stream has a line longer than {limit} bytes")
            }
            Self::EventTooLarge { limit: 1 } => {
                f.write_str("the stream has an event larger than 1 byte")
            }
            Self::EventTooLarge { limit } => {
                write!(f, "the stream has an event larger than {limit} bytes")
            }
            Self::HeldTooMuch { limit: 1 } => {
                f.write_str("the stream asks to hold more than 1 byte")
            }
            Self::HeldTooMuch { limit } => {
                write!(f, "the stream asks to hold more than {limit} bytes")
            }
            Self::IdBreaksLine => f.write_str("the id holds a line break"),
            Self::IdHoldsNull => f.write_str("the id holds NUL"),
            Self::IdUnsendable => f.write_str("the id cannot be sent back in a header"),
            Self::NameBreaksLine => f.write_str("the event name holds a line break"),
            Self::RetryTooLong => f.write_str("the retry is longer than a reader takes"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_has_a_kind_and_a_message_without_the_stream() {
        let errors = [
            (
                Error::LineTooLong { limit: 4 },
                "line_too_long",
                "the stream has a line longer than 4 bytes",
            ),
            (
                Error::EventTooLarge { limit: 5 },
                "event_too_large",
                "the stream has an event larger than 5 bytes",
            ),
            (
                Error::HeldTooMuch { limit: 6 },
                "held_too_much",
                "the stream asks to hold more than 6 bytes",
            ),
            (
                Error::LineTooLong { limit: 1 },
                "line_too_long",
                "the stream has a line longer than 1 byte",
            ),
            (
                Error::EventTooLarge { limit: 1 },
                "event_too_large",
                "the stream has an event larger than 1 byte",
            ),
            (
                Error::HeldTooMuch { limit: 1 },
                "held_too_much",
                "the stream asks to hold more than 1 byte",
            ),
            (
                Error::IdBreaksLine,
                "id_breaks_line",
                "the id holds a line break",
            ),
            (Error::IdHoldsNull, "id_holds_null", "the id holds NUL"),
            (
                Error::IdUnsendable,
                "id_unsendable",
                "the id cannot be sent back in a header",
            ),
            (
                Error::NameBreaksLine,
                "name_breaks_line",
                "the event name holds a line break",
            ),
            (
                Error::RetryTooLong,
                "retry_too_long",
                "the retry is longer than a reader takes",
            ),
        ];
        for (error, kind, message) in errors {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), message);
        }
    }
}
