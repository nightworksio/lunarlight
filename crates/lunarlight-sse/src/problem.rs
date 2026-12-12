//! A stream that was not read on, or an event that was not written,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// What it means that a stream passed a limit: what it carried up to that
/// place was read, and nothing after it.
const STOPPED: &str = "The events before that place were read, and nothing after it.";

/// What it means that an event was refused: nothing of it is in the stream.
const UNSENT: &str = "Nothing of the event was written.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::LineTooLong { .. } | Self::EventTooLarge { .. } | Self::HeldTooMuch { .. } => (
                "The event stream is larger in one place than this application reads.",
                STOPPED,
                "Check that the address serves the stream you meant, or raise the limit.",
            ),
            Self::IdBreaksLine | Self::IdHoldsNull => (
                "The event cannot be written.",
                UNSENT,
                "Give the event an id without a line break or NUL.",
            ),
            Self::IdUnsendable => (
                "The stream cannot be resumed from the id kept.",
                "Nothing was asked of the server.",
                "Resume from an id of printable ASCII, with no space at either end.",
            ),
            Self::NameBreaksLine => (
                "The event cannot be written.",
                UNSENT,
                "Give the event a name without a line break.",
            ),
            Self::RetryTooLong => (
                "The event cannot be written.",
                UNSENT,
                "Ask for a shorter wait before the client reconnects.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_STREAM = "ACME-1" { status: 502, title: "No stream", docs: "Try another address." }
    }

    #[test]
    fn each_error_says_what_it_means_and_what_to_do() {
        let cases = [
            (Error::LineTooLong { limit: 1 }, STOPPED, "Check that"),
            (Error::EventTooLarge { limit: 1 }, STOPPED, "Check that"),
            (Error::HeldTooMuch { limit: 1 }, STOPPED, "Check that"),
            (Error::IdBreaksLine, UNSENT, "Give the event an id"),
            (Error::IdHoldsNull, UNSENT, "Give the event an id"),
            (
                Error::IdUnsendable,
                "Nothing was asked of the server.",
                "Resume from an id",
            ),
            (Error::NameBreaksLine, UNSENT, "Give the event a name"),
            (Error::RetryTooLong, UNSENT, "Ask for a shorter"),
        ];
        for (error, means, todo) in cases {
            let problem = error.explain(NO_STREAM);
            assert_eq!(problem.code(), NO_STREAM);
            assert_eq!(problem.means(), means, "{error}");
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
        assert_eq!(
            Error::LineTooLong { limit: 1 }.explain(NO_STREAM).what(),
            "The event stream is larger in one place than this application reads."
        );
        assert_eq!(
            Error::RetryTooLong.explain(NO_STREAM).what(),
            "The event cannot be written."
        );
    }
}
