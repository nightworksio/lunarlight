//! Why a question has no answer, told apart by what a page does about it.

use std::time::Duration;

use lunarlight_http::{HttpError, Response, UnansweredKind};
use lunarlight_said::Message;

use crate::document::Problem;
use crate::messages;

/// Why a question has no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The session ended, or there is none: the person signs in, and what
    /// they wrote is kept for after.
    Ended,
    /// The service answered with a failure: its [`Problem`] says which, where
    /// it wrote one.
    Refused,
    /// There is no network, or the service cannot be reached, and the
    /// question was not sent: it can be asked again as it is.
    Offline,
    /// The question was sent and nothing came back, or not all of it, or not
    /// in time. A change may have been made.
    Unanswered,
    /// The service answered, with what is not of the type it is read as.
    Unreadable,
    /// The question cannot be asked as it is written: the application's own
    /// fault, whoever asks it.
    Unsendable,
}

impl Kind {
    /// Every kind, in the order they are declared.
    pub const ALL: [Self; 6] = [
        Self::Ended,
        Self::Refused,
        Self::Offline,
        Self::Unanswered,
        Self::Unreadable,
        Self::Unsendable,
    ];

    /// The kind's name, in `snake_case`: what a caller logs and matches on.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ended => "ended",
            Self::Refused => "refused",
            Self::Offline => "offline",
            Self::Unanswered => "unanswered",
            Self::Unreadable => "unreadable",
            Self::Unsendable => "unsendable",
        }
    }
}

impl Kind {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Ended => messages::kind_ended(),
            Self::Refused => messages::kind_refused(),
            Self::Offline => messages::kind_offline(),
            Self::Unanswered => messages::kind_unanswered(),
            Self::Unreadable => messages::kind_unreadable(),
            Self::Unsendable => messages::kind_unsendable(),
        }
    }
}

lunarlight_said::says!(Kind);

/// Why a question has no answer, and what came back where anything did.
///
/// It holds no text of an answer but its [`Problem`]'s, and prints none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientError {
    reason: Kind,
    status: Option<u16>,
    retry_after: Option<Duration>,
    cause: Cause,
}

/// What is known beside the kind.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Cause {
    /// What the service said.
    Said(Box<Problem>),
    /// Why nothing answered, as the client under this one says it.
    Http(Box<HttpError>),
    /// Where the answer is off its type, a line and a column.
    At(usize, usize),
    /// What is wrong with the question or the answer.
    Why(Why),
    /// Nothing.
    Nothing,
}

/// What is wrong with a question that cannot be asked, or with an answer that
/// is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Why {
    /// The body cannot be written as JSON.
    Body,
    /// The path leads out of the address every question is below.
    Path,
    /// The answer is longer than its question reads.
    TooLong,
}

impl Why {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Body => messages::why_body(),
            Self::Path => messages::why_path(),
            Self::TooLong => messages::why_too_long(),
        }
    }
}

lunarlight_said::says!(Why);

impl ClientError {
    /// The error of a question that cannot be asked, `why`.
    pub(crate) const fn unsendable(why: Why) -> Self {
        Self {
            reason: Kind::Unsendable,
            status: None,
            retry_after: None,
            cause: Cause::Why(why),
        }
    }

    /// The error of an answer of `status` that is not JSON of its type, as
    /// `error` says: where it is off, and not what stands there, which
    /// `serde_json` quotes. For a [`Reading`](crate::Reading) of an
    /// application's own.
    #[must_use]
    pub fn unreadable(status: u16, error: &serde_json::Error) -> Self {
        Self::placed(status, error.line(), error.column())
    }

    /// The error of an answer of `status` that is not JSON of its type, off
    /// at `line` and `column`, each counted from 1.
    pub(crate) const fn placed(status: u16, line: usize, column: usize) -> Self {
        Self {
            reason: Kind::Unreadable,
            status: Some(status),
            retry_after: None,
            cause: Cause::At(line, column),
        }
    }

    /// The error of `response`, which is longer than its question reads and
    /// so has no body. For whoever sends through a [`Client`](crate::Client)
    /// as an `Http` and hands the answer on.
    #[must_use]
    pub const fn too_long(response: &Response) -> Self {
        Self {
            reason: Kind::Unreadable,
            status: Some(response.status),
            retry_after: None,
            cause: Cause::Why(Why::TooLong),
        }
    }

    /// The error of `response`, a failure that says `problem`, where the
    /// session has `ended` by it or not.
    pub(crate) fn refused(response: &Response, problem: Option<Problem>, ended: bool) -> Self {
        Self {
            reason: if ended { Kind::Ended } else { Kind::Refused },
            status: Some(response.status),
            retry_after: response.retry_after(),
            cause: problem.map_or(Cause::Nothing, |problem| Cause::Said(Box::new(problem))),
        }
    }

    /// Why it has no answer, for a caller that matches on it.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.reason
    }

    /// The kind's name, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// The status the service answered on, where it answered.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.status
    }

    /// What the service said, where it wrote a problem.
    #[must_use]
    pub fn problem(&self) -> Option<&Problem> {
        match &self.cause {
            Cause::Said(problem) => Some(problem),
            _ => None,
        }
    }

    /// Why nothing answered, as the client under this one says it.
    #[must_use]
    pub fn http(&self) -> Option<&HttpError> {
        match &self.cause {
            Cause::Http(error) => Some(error),
            _ => None,
        }
    }

    /// How long the service asks to wait before it is asked again.
    #[must_use]
    pub const fn retry_after(&self) -> Option<Duration> {
        self.retry_after
    }

    /// Whether what was asked for may have been done all the same: it was
    /// sent, and no failure came back that says it was not. A page says so of
    /// a change, and reads what is there before it asks again.
    ///
    /// A refusal says it was not done, but one of a status that is not the
    /// request's fault does not: a proxy that waited too long for the
    /// application answers `504` for a change the application made, and a
    /// form that was taken may be answered with a redirect.
    #[must_use]
    pub const fn may_be_done(&self) -> bool {
        match self.reason {
            Kind::Unanswered | Kind::Unreadable => true,
            Kind::Refused => matches!(self.status, Some(300..=399 | 500..)),
            Kind::Ended | Kind::Offline | Kind::Unsendable => false,
        }
    }
}

impl From<HttpError> for ClientError {
    fn from(error: HttpError) -> Self {
        let reason = match error.unanswered() {
            UnansweredKind::Unsendable | UnansweredKind::Refused => Kind::Unsendable,
            UnansweredKind::Unconnected => Kind::Offline,
            _ => Kind::Unanswered,
        };
        Self {
            reason,
            status: None,
            retry_after: None,
            cause: Cause::Http(Box::new(error)),
        }
    }
}

impl ClientError {
    fn message(&self) -> Message<'_> {
        let what = match self.status {
            Some(status) => messages::part_status(&self.reason, status),
            None => self.reason.message(),
        };
        match &self.cause {
            Cause::Said(problem) => match problem.code().or(problem.kind()) {
                Some(name) => messages::part_code(&what, name).into_owned(),
                None => what,
            },
            Cause::Http(error) => lunarlight_said::joined::because(&what, &**error).into_owned(),
            Cause::At(line, column) => messages::part_place(&what, *line, *column).into_owned(),
            Cause::Why(why) => lunarlight_said::joined::because(&what, why).into_owned(),
            Cause::Nothing => what,
        }
    }
}

lunarlight_said::says!(ClientError);

impl std::error::Error for ClientError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.cause {
            Cause::Http(error) => Some(error),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::Headers;
    use lunarlight_said::Says as _;
    use lunarlight_secret::SecretText;

    use super::*;

    fn unanswered(kind: UnansweredKind) -> ClientError {
        let url = SecretText::plain("https://notes.example/api");
        HttpError::new(kind, &url, "the tunnel").into()
    }

    fn unreadable() -> ClientError {
        let error = serde_json::from_str::<u8>("\"s3cret\"").unwrap_err();
        ClientError::unreadable(200, &error)
    }

    #[test]
    fn each_kind_has_a_name_and_a_sentence_of_its_own() {
        let names: Vec<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();
        assert_eq!(
            names,
            [
                "ended",
                "refused",
                "offline",
                "unanswered",
                "unreadable",
                "unsendable"
            ]
        );
        let said: Vec<String> = Kind::ALL.iter().map(ToString::to_string).collect();
        assert_eq!(
            said,
            [
                "the session ended",
                "the service refused the request",
                "the service cannot be reached",
                "the service did not answer",
                "the answer is not of its type",
                "the request cannot be sent",
            ]
        );
    }

    #[test]
    fn what_did_not_answer_is_told_by_whether_it_was_sent() {
        for (kind, reason, done) in [
            (UnansweredKind::Unsendable, Kind::Unsendable, false),
            (UnansweredKind::Refused, Kind::Unsendable, false),
            (UnansweredKind::Unconnected, Kind::Offline, false),
            (UnansweredKind::Broken, Kind::Unanswered, true),
            (UnansweredKind::TimedOut, Kind::Unanswered, true),
        ] {
            let error = unanswered(kind);
            assert_eq!((error.reason(), error.may_be_done()), (reason, done));
            assert_eq!(error.kind(), reason.name());
            assert_eq!(error.http().map(HttpError::unanswered), Some(kind));
            assert_eq!((error.status(), error.problem()), (None, None));
            assert!(std::error::Error::source(&error).is_some());
            assert!(error.to_string().contains(": https://notes.example/api "));
        }
    }

    #[test]
    fn an_answer_off_its_type_says_where_and_never_what() {
        let error = unreadable();
        assert_eq!(error.reason(), Kind::Unreadable);
        assert!(error.may_be_done());
        assert_eq!(
            error.to_string(),
            "the answer is not of its type, with 200: line 1, column 8"
        );
        assert!(!format!("{error:?}").contains("s3cret"));
        let long = ClientError::too_long(&Response::new(200, Headers::new(), ""));
        assert_eq!(
            long.to_string(),
            "the answer is not of its type, with 200: it is longer than is read"
        );
        assert!(std::error::Error::source(&long).is_none());
    }

    #[test]
    fn a_question_that_cannot_be_asked_says_why() {
        for (why, sentence) in [
            (Why::Body, "its body cannot be written as JSON"),
            (Why::Path, "its path is not below the address"),
        ] {
            let error = ClientError::unsendable(why);
            assert_eq!(error.reason(), Kind::Unsendable);
            assert_eq!(
                error.to_string(),
                format!("the request cannot be sent: {sentence}")
            );
        }
    }

    #[test]
    fn a_service_that_failed_does_not_say_that_nothing_was_done() {
        let refused = |status, ended| {
            let response = Response::new(status, Headers::new(), "");
            ClientError::refused(&response, None, ended).may_be_done()
        };
        for status in [300, 303, 399, 500, 502, 504, 599] {
            assert!(refused(status, false), "{status}");
        }
        for status in [200, 299, 400, 409, 499] {
            assert!(!refused(status, false), "{status}");
        }
        assert!(!refused(500, true));
    }

    #[test]
    fn a_refusal_says_its_code_or_its_kind_and_how_long_to_wait() {
        let headers = Headers::received([("Retry-After", "7")]);
        let response = Response::new(429, headers, "");
        let refused = |document: &str, ended| {
            ClientError::refused(&response, Problem::read(document.as_bytes()), ended)
        };
        let coded = refused(r#"{"code": "NOTES-4", "kind": "taken"}"#, false);
        assert_eq!((coded.reason(), coded.status()), (Kind::Refused, Some(429)));
        assert_eq!(coded.retry_after(), Some(Duration::from_secs(7)));
        assert!(!coded.may_be_done());
        assert_eq!(
            coded.to_string(),
            "the service refused the request, with 429: \"NOTES-4\""
        );
        // The code is the service's word, which no reader of the message is owed.
        assert_eq!(
            coded.said().json(),
            r#"{"id":"client.part.code","arguments":{"what":{"id":"client.part.status","arguments":{"what":{"id":"client.kind.refused","arguments":{}},"status":429}},"code":null}}"#
        );
        let ended = refused(r#"{"kind": "session_idle"}"#, true);
        assert_eq!(
            ended.to_string(),
            "the session ended, with 429: \"session_idle\""
        );
        assert_eq!(
            ended.problem().and_then(Problem::kind),
            Some("session_idle")
        );
        for bare in [refused("{}", false), refused("", false)] {
            assert_eq!(
                bare.to_string(),
                "the service refused the request, with 429"
            );
            assert_eq!(bare.http(), None);
        }
    }
}
