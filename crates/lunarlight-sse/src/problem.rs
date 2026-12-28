//! A stream that was not read on, or an event that was not written,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;
use crate::messages;

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::LineTooLong { .. } | Self::EventTooLarge { .. } | Self::HeldTooMuch { .. } => (
                messages::explained_larger_what(),
                messages::explained_stopped(),
                messages::explained_larger_todo(),
            ),
            Self::IdBreaksLine | Self::IdHoldsNull => (
                messages::explained_unwritten_what(),
                messages::explained_unsent(),
                messages::explained_id_todo(),
            ),
            Self::IdUnsendable => (
                messages::explained_resume_what(),
                messages::explained_resume_means(),
                messages::explained_resume_todo(),
            ),
            Self::NameBreaksLine => (
                messages::explained_unwritten_what(),
                messages::explained_unsent(),
                messages::explained_name_todo(),
            ),
            Self::RetryTooLong => (
                messages::explained_unwritten_what(),
                messages::explained_unsent(),
                messages::explained_retry_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    const STOPPED: &str = "The events before that place were read, and nothing after it.";
    const UNSENT: &str = "Nothing of the event was written.";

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
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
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
