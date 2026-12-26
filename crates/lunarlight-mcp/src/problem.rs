//! A server that was not built, an answer that was not taken, a line that
//! was not read or a request that was not let in, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{Error, Reason};

/// What it means that a server was not built.
const UNBUILT: &str = "The server is not built, so it answers nothing.";

/// What it means that an answer or a progress was not taken.
const UNTAKEN: &str = "The session is as it was, and the request is still to be answered.";

/// What it means that a line was not read or not written.
const UNREAD: &str = "Nothing of the line was handed on, and the lines after it are read.";

/// What it means that a request over HTTP was not let in.
const REFUSED: &str = "The request reached no session, and is answered with the status alone.";

/// What it means that a stream did not do what it was asked.
const UNSTREAMED: &str = "The stream is as it was, and nothing was written for it.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Reason::Name | Reason::Duplicate | Reason::TooMany => (
                "A tool, a resource or a prompt cannot be listed as it is named.",
                UNBUILT,
                "Give each a name of its own within the server's limits.",
            ),
            Reason::Schema => (
                "A tool's schema is not one the server reads.",
                UNBUILT,
                "Give a JSON Schema object of draft 2020-12 with the keywords `schema` takes.",
            ),
            Reason::Unasked | Reason::Mismatched | Reason::Unsupported => (
                "An answer does not fit what the session asked.",
                UNTAKEN,
                "Answer each question once, with the kind of outcome it asks for.",
            ),
            Reason::Structured | Reason::OffSchema => (
                "What a tool gave is not what its output schema promises.",
                UNTAKEN,
                "Give a JSON object that meets the schema, or say that the tool failed.",
            ),
            Reason::Progress => (
                "A progress is not above the one before it.",
                UNTAKEN,
                "Report a finite number that grows with each report.",
            ),
            Reason::TooLarge | Reason::Encoding => (
                "A line a client wrote could not be read.",
                UNREAD,
                "Raise the limit where the client's messages are this long.",
            ),
            Reason::Newline => (
                "A message to write holds a line end.",
                UNREAD,
                "Write each message as one line of compact JSON.",
            ),
            Reason::Origin => (
                "A request came from a page the endpoint does not serve.",
                REFUSED,
                "Add the page's origin to the gate where it is the application's own.",
            ),
            Reason::Method | Reason::Accept | Reason::Version => (
                "A request is not one the endpoint takes.",
                REFUSED,
                "Send a POST, a GET or a DELETE as the protocol's transport writes it.",
            ),
            Reason::SessionId | Reason::NoSession | Reason::UnknownSession => (
                "A request names no session the application holds.",
                REFUSED,
                "Begin a session with an initialize request that carries no session id.",
            ),
            Reason::EventId | Reason::Forgotten | Reason::State | Reason::Retry => (
                "A stream cannot be taken up as asked.",
                UNSTREAMED,
                "Resume from an event id the stream gave and still keeps.",
            ),
            Reason::Unrandom => (
                "The host had no random bytes for a session's id.",
                "No session was begun, and no guessable id was made in its place.",
                "Check the host's source of randomness.",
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
        }
        assert_eq!(
            Error::new(Reason::Schema).explain(NO_ANSWER).what(),
            "A tool's schema is not one the server reads."
        );
    }
}
