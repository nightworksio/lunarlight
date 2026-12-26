//! Why a server was not built, an answer not taken, a line not read or a
//! request over HTTP not let in.

use std::fmt;

/// Why a server was not built, an answer not taken, a line not read or a
/// request over HTTP not let in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// A name or a URI is empty, longer than the limits take, or holds a
    /// control character.
    Name,
    /// Two tools, two prompts, two arguments of one prompt, two resources
    /// or two templates have one name or one URI.
    Duplicate,
    /// There are more entries of one kind than the limits take.
    TooMany,
    /// A tool's schema is not a JSON Schema object this server reads.
    Schema,
    /// The ticket names no request the session holds: it was answered, it
    /// was cancelled, or it was never asked.
    Unasked,
    /// The outcome is of another kind than what was asked: a prompt where
    /// a tool was called.
    Mismatched,
    /// What a tool gave is not a JSON object within the limits, with each
    /// member once.
    Structured,
    /// What a tool gave does not meet its output schema, or it has an
    /// output schema and gave nothing structured.
    OffSchema,
    /// The outcome holds what the session's revision has no form for.
    Unsupported,
    /// A progress is no finite number, or not above the one before it.
    Progress,
    /// A line, or a message, is longer than the limits take.
    TooLarge,
    /// A line is not UTF-8.
    Encoding,
    /// A message to write holds a line end, which would end its line.
    Newline,
    /// A request's `Origin` is not one the gate allows.
    Origin,
    /// A request's method is not one the endpoint takes.
    Method,
    /// A request's `Accept` does not take what the endpoint answers with.
    Accept,
    /// A request's `MCP-Protocol-Version` names no revision spoken.
    Version,
    /// A request's `Mcp-Session-Id` is no session id as one is written.
    SessionId,
    /// A request names no session where it must.
    NoSession,
    /// A request names a session the application does not hold.
    UnknownSession,
    /// A `Last-Event-ID` is no event id of the stream it is given to.
    EventId,
    /// The events after a `Last-Event-ID` are kept no more.
    Forgotten,
    /// A stream's kept state is not what a stream writes.
    State,
    /// A wait to ask a client for is longer than a stream can say.
    Retry,
    /// The host had no random bytes to draw a session's id from.
    Unrandom,
}

impl Reason {
    /// Every reason, in the order they are declared.
    pub const ALL: [Self; 25] = [
        Self::Name,
        Self::Duplicate,
        Self::TooMany,
        Self::Schema,
        Self::Unasked,
        Self::Mismatched,
        Self::Structured,
        Self::OffSchema,
        Self::Unsupported,
        Self::Progress,
        Self::TooLarge,
        Self::Encoding,
        Self::Newline,
        Self::Origin,
        Self::Method,
        Self::Accept,
        Self::Version,
        Self::SessionId,
        Self::NoSession,
        Self::UnknownSession,
        Self::EventId,
        Self::Forgotten,
        Self::State,
        Self::Retry,
        Self::Unrandom,
    ];

    /// The reason's name, in `snake_case`: the word a vector expects, the
    /// same in every language whatever the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Name => "bad_name",
            Self::Duplicate => "duplicate",
            Self::TooMany => "too_many",
            Self::Schema => "bad_schema",
            Self::Unasked => "unasked",
            Self::Mismatched => "mismatched",
            Self::Structured => "bad_structured",
            Self::OffSchema => "off_schema",
            Self::Unsupported => "unsupported",
            Self::Progress => "bad_progress",
            Self::TooLarge => "too_large",
            Self::Encoding => "not_utf8",
            Self::Newline => "embedded_newline",
            Self::Origin => "origin",
            Self::Method => "method",
            Self::Accept => "not_acceptable",
            Self::Version => "bad_version",
            Self::SessionId => "bad_session",
            Self::NoSession => "no_session",
            Self::UnknownSession => "unknown_session",
            Self::EventId => "bad_event_id",
            Self::Forgotten => "forgotten",
            Self::State => "bad_state",
            Self::Retry => "bad_retry",
            Self::Unrandom => "unrandom",
        }
    }

    /// What the reason means, as a sentence without its full stop.
    pub(crate) const fn says(self) -> &'static str {
        match self {
            Self::Name => "a name or a URI is empty, too long, or holds a control character",
            Self::Duplicate => "a name or a URI is given twice",
            Self::TooMany => "there are more entries than the limits take",
            Self::Schema => "the schema is not a JSON Schema object this server reads",
            Self::Unasked => "the ticket names no request the session holds",
            Self::Mismatched => "the outcome is of another kind than what was asked",
            Self::Structured => "what the tool gave is not a JSON object within the limits",
            Self::OffSchema => "what the tool gave does not meet its output schema",
            Self::Unsupported => "the outcome holds what the session's revision has no form for",
            Self::Progress => "the progress is no finite number above the one before it",
            Self::TooLarge => "the message is longer than the limits take",
            Self::Encoding => "the line is not UTF-8",
            Self::Newline => "the message holds a line end",
            Self::Origin => "the request's Origin is not one the gate allows",
            Self::Method => "the endpoint does not take the request's method",
            Self::Accept => "the request does not accept what the endpoint answers with",
            Self::Version => "the request names a revision of the protocol that is not spoken",
            Self::SessionId => "the request's session id is not written as one",
            Self::NoSession => "the request names no session",
            Self::UnknownSession => "the request names a session that is not held",
            Self::EventId => "the event id is none of the stream's",
            Self::Forgotten => "the events after the event id are kept no more",
            Self::State => "the state is not what a stream writes",
            Self::Retry => "the wait is longer than a stream can say",
            Self::Unrandom => "the host gave no random bytes",
        }
    }

    /// The status a request over HTTP is answered with where it is refused
    /// for this reason, and nothing for a reason no request is refused for.
    #[must_use]
    pub const fn status(self) -> Option<u16> {
        match self {
            Self::Origin => Some(403),
            Self::Method => Some(405),
            Self::Accept => Some(406),
            Self::UnknownSession => Some(404),
            Self::Version | Self::SessionId | Self::NoSession | Self::EventId | Self::Forgotten => {
                Some(400)
            }
            _ => None,
        }
    }
}

/// Why a server was not built, an answer not taken, a line not read or a
/// request over HTTP not let in.
///
/// It holds its reason and, for a schema, a word of the schema reader's:
/// the kind of its refusal, or the keyword a value does not meet. It never
/// holds a message, a name or a value, so any of it may be printed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Error {
    reason: Reason,
    detail: Option<&'static str>,
}

impl Error {
    /// An error for `reason` and nothing more.
    pub(crate) const fn new(reason: Reason) -> Self {
        Self {
            reason,
            detail: None,
        }
    }

    /// An error for `reason`, with the schema reader's word `detail`.
    pub(crate) const fn because(reason: Reason, detail: &'static str) -> Self {
        Self {
            reason,
            detail: Some(detail),
        }
    }

    /// Why it failed.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// Its reason's name, in `snake_case`, as [`Reason::name`] says it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// The schema reader's word for it, for [`Reason::Schema`] the kind of
    /// its refusal and for [`Reason::OffSchema`] the keyword not met.
    #[must_use]
    pub const fn detail(&self) -> Option<&'static str> {
        self.detail
    }

    /// The status a request over HTTP is answered with where this refused
    /// it, as [`Reason::status`] says.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.reason.status()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.reason.says())?;
        if let Some(detail) = self.detail {
            write!(f, ": {detail}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn each_reason_has_its_own_name_and_its_own_sentence() {
        let names: BTreeSet<&str> = Reason::ALL.iter().map(|reason| reason.name()).collect();
        assert_eq!(names.len(), Reason::ALL.len());
        let sayings: BTreeSet<&str> = Reason::ALL.iter().map(|reason| reason.says()).collect();
        assert_eq!(sayings.len(), Reason::ALL.len());
        for reason in Reason::ALL {
            let error = Error::new(reason);
            assert_eq!(error.reason(), reason);
            assert_eq!(error.kind(), reason.name());
            assert_eq!(error.to_string(), reason.says());
            assert_eq!(error.detail(), None);
            assert_eq!(error.status(), reason.status());
        }
        assert_eq!(Reason::Name.name(), "bad_name");
        assert_eq!(Reason::Unrandom.name(), "unrandom");
    }

    #[test]
    fn a_refusal_over_http_has_its_status_and_no_other_reason_has_one() {
        let statuses: Vec<(&str, u16)> = Reason::ALL
            .iter()
            .filter_map(|reason| Some((reason.name(), reason.status()?)))
            .collect();
        assert_eq!(
            statuses,
            [
                ("origin", 403),
                ("method", 405),
                ("not_acceptable", 406),
                ("bad_version", 400),
                ("bad_session", 400),
                ("no_session", 400),
                ("unknown_session", 404),
                ("bad_event_id", 400),
                ("forgotten", 400),
            ]
        );
    }

    #[test]
    fn an_error_says_its_reason_and_the_schema_readers_word() {
        let error = Error::because(Reason::OffSchema, "required");
        assert_eq!(error.detail(), Some("required"));
        assert_eq!(
            error.to_string(),
            "what the tool gave does not meet its output schema: required"
        );
        let boxed: Box<dyn std::error::Error> = Box::new(error);
        assert!(boxed.source().is_none());
    }
}
