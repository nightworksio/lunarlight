//! Why a server was not built, an answer not taken, a line not read or a
//! request over HTTP not let in.

use lunarlight_said::{Message, Name};

use crate::messages;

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
    fn message(self) -> Message<'static> {
        match self {
            Self::Name => messages::reason_bad_name(),
            Self::Duplicate => messages::reason_duplicate(),
            Self::TooMany => messages::reason_too_many(),
            Self::Schema => messages::reason_bad_schema(),
            Self::Unasked => messages::reason_unasked(),
            Self::Mismatched => messages::reason_mismatched(),
            Self::Structured => messages::reason_bad_structured(),
            Self::OffSchema => messages::reason_off_schema(),
            Self::Unsupported => messages::reason_unsupported(),
            Self::Progress => messages::reason_bad_progress(),
            Self::TooLarge => messages::reason_too_large(),
            Self::Encoding => messages::reason_not_utf8(),
            Self::Newline => messages::reason_embedded_newline(),
            Self::Origin => messages::reason_origin(),
            Self::Method => messages::reason_method(),
            Self::Accept => messages::reason_not_acceptable(),
            Self::Version => messages::reason_bad_version(),
            Self::SessionId => messages::reason_bad_session(),
            Self::NoSession => messages::reason_no_session(),
            Self::UnknownSession => messages::reason_unknown_session(),
            Self::EventId => messages::reason_bad_event_id(),
            Self::Forgotten => messages::reason_forgotten(),
            Self::State => messages::reason_bad_state(),
            Self::Retry => messages::reason_bad_retry(),
            Self::Unrandom => lunarlight_said::refused::host_unrandom().into(),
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

lunarlight_said::says!(Reason);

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

impl Error {
    fn message(&self) -> Message<'_> {
        match self.detail {
            Some(detail) => messages::part_detail(&self.reason, Name::of(detail)),
            None => self.reason.message(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use lunarlight_said::Says as _;

    use super::*;

    #[test]
    fn each_reason_has_its_own_name_and_its_own_sentence() {
        let names: BTreeSet<&str> = Reason::ALL.iter().map(|reason| reason.name()).collect();
        assert_eq!(names.len(), Reason::ALL.len());
        let sayings: BTreeSet<String> = Reason::ALL.iter().map(ToString::to_string).collect();
        assert_eq!(sayings.len(), Reason::ALL.len());
        for reason in Reason::ALL {
            let error = Error::new(reason);
            assert_eq!(error.reason(), reason);
            assert_eq!(error.kind(), reason.name());
            assert_eq!(error.to_string(), reason.to_string());
            // A host that gave no random bytes is said as every crate says it.
            let id = match reason {
                Reason::Unrandom => "said.refused.host_unrandom".to_owned(),
                _ => format!("mcp.reason.{}", reason.name()),
            };
            assert_eq!(error.said().id(), id);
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
        assert_eq!(
            error.said().json(),
            r#"{"id":"mcp.part.detail","arguments":{"what":{"id":"mcp.reason.off_schema","arguments":{}},"detail":"required"}}"#
        );
        let boxed: Box<dyn std::error::Error> = Box::new(error);
        assert!(boxed.source().is_none());
    }
}
