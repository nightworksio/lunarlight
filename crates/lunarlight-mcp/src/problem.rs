//! A server that was not built, an answer that was not taken, a line that
//! was not read or a request that was not let in, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{Error, Reason};
use crate::messages;

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Reason::Name | Reason::Duplicate | Reason::TooMany => (
                messages::explained_entry_what(),
                messages::explained_unbuilt(),
                messages::explained_entry_todo(),
            ),
            Reason::Schema => (
                messages::explained_schema_what(),
                messages::explained_unbuilt(),
                messages::explained_schema_todo(),
            ),
            Reason::Unasked | Reason::Mismatched | Reason::Unsupported => (
                messages::explained_answer_what(),
                messages::explained_untaken(),
                messages::explained_answer_todo(),
            ),
            Reason::Structured | Reason::OffSchema => (
                messages::explained_given_what(),
                messages::explained_untaken(),
                messages::explained_given_todo(),
            ),
            Reason::Progress => (
                messages::explained_progress_what(),
                messages::explained_untaken(),
                messages::explained_progress_todo(),
            ),
            Reason::TooLarge | Reason::Encoding => (
                messages::explained_line_what(),
                messages::explained_unread(),
                messages::explained_line_todo(),
            ),
            Reason::Newline => (
                messages::explained_newline_what(),
                messages::explained_unread(),
                messages::explained_newline_todo(),
            ),
            Reason::Origin => (
                messages::explained_origin_what(),
                messages::explained_refused(),
                messages::explained_origin_todo(),
            ),
            Reason::Method | Reason::Accept | Reason::Version => (
                messages::explained_request_what(),
                messages::explained_refused(),
                messages::explained_request_todo(),
            ),
            Reason::SessionId | Reason::NoSession | Reason::UnknownSession => (
                messages::explained_session_what(),
                messages::explained_refused(),
                messages::explained_session_todo(),
            ),
            Reason::EventId | Reason::Forgotten | Reason::State | Reason::Retry => (
                messages::explained_stream_what(),
                messages::explained_unstreamed(),
                messages::explained_stream_todo(),
            ),
            Reason::Unrandom => (
                messages::explained_unrandom_what(),
                messages::explained_unrandom_means(),
                messages::explained_unrandom_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    const UNBUILT: &str = "The server is not built, so it answers nothing.";
    const UNTAKEN: &str = "The session is as it was, and the request is still to be answered.";
    const UNREAD: &str = "Nothing of the line was handed on, and the lines after it are read.";
    const REFUSED: &str = "The request reached no session, and is answered with the status alone.";
    const UNSTREAMED: &str = "The stream is as it was, and nothing was written for it.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_ANSWER = "ACME-1" { status: 500, title: "No answer", docs: "Try again." }
    }

    #[test]
    fn each_reason_says_what_it_means_and_what_to_do() {
        let cases = [
            (Reason::Name, UNBUILT, "Give each a name"),
            (Reason::Duplicate, UNBUILT, "Give each a name"),
            (Reason::TooMany, UNBUILT, "Give each a name"),
            (Reason::Schema, UNBUILT, "Give a JSON Schema object"),
            (Reason::Unasked, UNTAKEN, "Answer each question once"),
            (Reason::Mismatched, UNTAKEN, "Answer each question once"),
            (Reason::Unsupported, UNTAKEN, "Answer each question once"),
            (Reason::Structured, UNTAKEN, "Give a JSON object"),
            (Reason::OffSchema, UNTAKEN, "Give a JSON object"),
            (Reason::Progress, UNTAKEN, "Report a finite number"),
            (Reason::TooLarge, UNREAD, "Raise the limit"),
            (Reason::Encoding, UNREAD, "Raise the limit"),
            (Reason::Newline, UNREAD, "Write each message"),
            (Reason::Origin, REFUSED, "Add the page's origin"),
            (Reason::Method, REFUSED, "Send a POST"),
            (Reason::Accept, REFUSED, "Send a POST"),
            (Reason::Version, REFUSED, "Send a POST"),
            (Reason::SessionId, REFUSED, "Begin a session"),
            (Reason::NoSession, REFUSED, "Begin a session"),
            (Reason::UnknownSession, REFUSED, "Begin a session"),
            (Reason::EventId, UNSTREAMED, "Resume from an event id"),
            (Reason::Forgotten, UNSTREAMED, "Resume from an event id"),
            (Reason::State, UNSTREAMED, "Resume from an event id"),
            (Reason::Retry, UNSTREAMED, "Resume from an event id"),
            (
                Reason::Unrandom,
                "No session was begun, and no guessable id was made in its place.",
                "Check the host's source",
            ),
        ];
        assert_eq!(cases.len(), Reason::ALL.len());
        for (reason, means, todo) in cases {
            let error = Error::new(reason);
            let problem = error.explain(NO_ANSWER);
            assert_eq!(problem.code(), NO_ANSWER);
            assert_eq!(problem.means(), means, "{reason:?}");
            assert!(problem.todo().starts_with(todo), "{reason:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{reason:?}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
        assert_eq!(
            Error::new(Reason::Schema).explain(NO_ANSWER).what(),
            "A tool's schema is not one the server reads."
        );
    }
}
