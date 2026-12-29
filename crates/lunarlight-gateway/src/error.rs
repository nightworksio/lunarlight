//! Why a frame was not read, a frame not sent, or a session stopped.

use std::time::Duration;

use lunarlight_http::{Credential, ServiceAnswer};
use lunarlight_json::{Refusal, Refused};
use lunarlight_said::Message;
use lunarlight_secret::withheld::Quoted;

use crate::messages;

/// Why a frame was not read, a frame not sent, or a session stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// A frame is not JSON.
    Unreadable,
    /// A frame is longer than the session reads.
    TooLarge,
    /// A frame nests deeper than the session reads.
    TooDeep,
    /// A frame names a member twice, which one reader takes as the first and
    /// another as the last, so it means two things.
    Repeated,
    /// A frame is JSON, and not written as the platform writes one: no
    /// object, or a member of another type than the protocol gives it.
    Malformed,
    /// Discord closed the connection with a code after which reconnecting
    /// cannot help: the token was refused, the shard or the API version is
    /// wrong, or the intents are not allowed.
    Closed,
    /// Slack ended the connection for good: Socket Mode was turned off for
    /// the app.
    Disabled,
    /// Slack refused the app-level token, or the request for a connection.
    Refused,
    /// The request for a connection may not reach the host it is for, or
    /// went unanswered as one no client sends, so asking again cannot help.
    Unreachable,
    /// The platform named a WebSocket address on a host outside the domains
    /// the session may connect to.
    Outside,
    /// A URL the caller gave is not a `wss` address with a host.
    Url,
    /// A token the caller gave is empty, or holds a byte that is not
    /// printable ASCII or a space, or a space at an end, so the header it is
    /// sent in cannot carry it as it is written.
    BadToken,
    /// A `User-Agent` the caller gave is empty, or holds a byte its header
    /// cannot carry as it is written: a line end in it would end the
    /// header and write another.
    BadAgent,
    /// There is no connection ready to send on.
    NotReady,
    /// What the caller asked to send is not JSON.
    Payload,
    /// What the caller asked to send is longer than the platform takes.
    Oversized,
    /// The caller asked to send what the session sends itself: a heartbeat,
    /// an identification or a resumption.
    Reserved,
    /// Sending more now would pass the platform's rate limit.
    Limited,
}

impl Reason {
    /// The reason's name, in `snake_case`: the word a vector expects, the
    /// same in every language whatever the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::TooLarge => "too_large",
            Self::TooDeep => "too_deep",
            Self::Repeated => "repeated",
            Self::Malformed => "malformed",
            Self::Closed => "closed",
            Self::Disabled => "disabled",
            Self::Refused => "refused",
            Self::Unreachable => "unreachable",
            Self::Outside => "outside",
            Self::Url => "bad_url",
            Self::BadToken => "bad_token",
            Self::BadAgent => "bad_agent",
            Self::NotReady => "not_ready",
            Self::Payload => "bad_payload",
            Self::Oversized => "oversized",
            Self::Reserved => "reserved",
            Self::Limited => "limited",
        }
    }

    const fn message(self) -> Message<'static> {
        match self {
            Self::Unreadable => messages::reason_unreadable(),
            Self::TooLarge => messages::reason_too_large(),
            Self::TooDeep => messages::reason_too_deep(),
            Self::Repeated => messages::reason_repeated(),
            Self::Malformed => messages::reason_malformed(),
            Self::Closed => messages::reason_closed(),
            Self::Disabled => messages::reason_disabled(),
            Self::Refused => messages::reason_refused(),
            Self::Unreachable => messages::reason_unreachable(),
            Self::Outside => messages::reason_outside(),
            Self::Url => messages::reason_bad_url(),
            Self::BadToken => Credential::refused(),
            Self::BadAgent => messages::reason_bad_agent(),
            Self::NotReady => messages::reason_not_ready(),
            Self::Payload => messages::reason_bad_payload(),
            Self::Oversized => messages::reason_oversized(),
            Self::Reserved => messages::reason_reserved(),
            Self::Limited => messages::reason_limited(),
        }
    }
}

/// Why a frame was not read, a frame not sent, or a session stopped.
///
/// It holds numbers, and of what the platform said only an error code that
/// is a short word, withheld as another system's words are. It never holds
/// a frame, so any of it may be printed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Error {
    reason: Reason,
    at: Option<usize>,
    code: Option<u16>,
    /// The status and the word of a refusal, and the wait of a send
    /// refused, as every client of a service holds them.
    answered: ServiceAnswer,
}

impl Error {
    /// An error for `reason` and nothing more.
    pub(crate) const fn new(reason: Reason) -> Self {
        Self {
            reason,
            at: None,
            code: None,
            answered: ServiceAnswer::NONE,
        }
    }

    /// The error, at byte `at` of the frame.
    pub(crate) fn at(self, at: usize) -> Self {
        Self {
            at: Some(at),
            ..self
        }
    }

    /// A connection closed with `code`, which reconnecting cannot help.
    pub(crate) fn closed(code: u16) -> Self {
        Self {
            code: Some(code),
            ..Self::new(Reason::Closed)
        }
    }

    /// A refusal, answered with `status`, named by the platform's `said`
    /// where it named it.
    pub(crate) fn refused(status: u16, said: Option<&str>) -> Self {
        Self {
            answered: ServiceAnswer::of(status).saying(said.map(Quoted::new)),
            ..Self::new(Reason::Refused)
        }
    }

    /// A send refused for the rate limit, which lets one more through after
    /// `wait`.
    pub(crate) fn limited(wait: Duration) -> Self {
        Self {
            answered: ServiceAnswer::NONE.waiting(Some(wait)),
            ..Self::new(Reason::Limited)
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

    /// The byte of the frame where it is wrong, where a frame was read.
    #[must_use]
    pub const fn offset(&self) -> Option<usize> {
        self.at
    }

    /// The close code the platform ended the connection with, for
    /// [`Reason::Closed`].
    #[must_use]
    pub const fn code(&self) -> Option<u16> {
        self.code
    }
}

/// What a text that is no frame is refused as: JSON that is no object is
/// malformed, as a frame that is not written as its platform writes one.
impl Refusal for Reason {
    const TOO_LARGE: Self = Self::TooLarge;
    const TOO_DEEP: Self = Self::TooDeep;
    const REPEATED: Self = Self::Repeated;
    const UNREADABLE: Self = Self::Unreadable;
    const NOT_AN_OBJECT: Self = Self::Malformed;
}

/// A text that is no frame, at the byte it is wrong at.
impl From<Refused<Reason>> for Error {
    fn from(refused: Refused<Reason>) -> Self {
        Self::new(refused.reason).at(refused.at)
    }
}

impl Error {
    /// The reason, then the offset, the close code, the status, the
    /// platform's word and the wait, where there are any.
    fn message(&self) -> Message<'static> {
        let mut said = self.reason.message();
        if let Some(at) = self.at {
            said = messages::part_at(&said, at).into_owned();
        }
        if let Some(code) = self.code {
            said = messages::part_code(&said, code).into_owned();
        }
        if let Some(status) = self.answered.status() {
            said = messages::part_status(&said, status).into_owned();
        }
        if let Some(word) = self.answered.said() {
            said = messages::part_said(&said, word.as_str()).into_owned();
        }
        match self.answered.retry_after() {
            Some(wait) => {
                let millis = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
                messages::part_wait(&said, millis).into_owned()
            }
            None => said,
        }
    }
}

lunarlight_said::says!(Error);

lunarlight_http::answers!(Error.answered:
    /// For [`Reason::Refused`].
    status,
    /// The error code the platform named a refusal by, where it is a short
    /// word.
    said,
    /// How long until the rate limit lets one more through, for
    /// [`Reason::Limited`].
    retry_after,
);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reason_has_its_own_name() {
        let reasons = [
            Reason::Unreadable,
            Reason::TooLarge,
            Reason::TooDeep,
            Reason::Repeated,
            Reason::Malformed,
            Reason::Closed,
            Reason::Disabled,
            Reason::Refused,
            Reason::Unreachable,
            Reason::Outside,
            Reason::Url,
            Reason::BadToken,
            Reason::BadAgent,
            Reason::NotReady,
            Reason::Payload,
            Reason::Oversized,
            Reason::Reserved,
            Reason::Limited,
        ];
        let names: std::collections::BTreeSet<&str> =
            reasons.iter().map(|reason| reason.name()).collect();
        assert_eq!(names.len(), reasons.len());
        let sayings: std::collections::BTreeSet<String> = reasons
            .iter()
            .map(|reason| reason.message().english().to_owned())
            .collect();
        assert_eq!(sayings.len(), reasons.len());
        for reason in reasons {
            let error = Error::new(reason);
            assert_eq!(error.reason(), reason);
            assert_eq!(error.kind(), reason.name());
            assert_eq!(error.to_string(), reason.message().english());
            let id = lunarlight_said::Says::said(&error).id().to_owned();
            match reason {
                Reason::BadToken => {
                    assert_eq!(id, lunarlight_said::Says::said(&Credential::refused()).id());
                }
                _ => assert_eq!(id, format!("gateway.reason.{}", reason.name())),
            }
        }
    }

    #[test]
    fn an_error_says_what_it_holds_and_nothing_of_the_frame() {
        let unreadable = Error::new(Reason::Unreadable).at(7);
        assert_eq!(unreadable.offset(), Some(7));
        assert_eq!(unreadable.to_string(), "the frame is not JSON, at byte 7");

        let closed = Error::closed(4004);
        assert_eq!(closed.code(), Some(4004));
        assert_eq!(closed.kind(), "closed");
        assert!(closed.to_string().ends_with(", with close code 4004"));

        let refused = Error::refused(200, Some("invalid_auth"));
        assert_eq!(refused.status(), Some(200));
        assert_eq!(refused.said().map(Quoted::as_str), Some("invalid_auth"));
        assert!(
            refused
                .to_string()
                .ends_with(", with status 200, saying invalid_auth")
        );
        assert_eq!(Error::refused(401, None).said(), None);

        let limited = Error::limited(Duration::from_millis(1_500));
        assert_eq!(limited.retry_after(), Some(Duration::from_millis(1_500)));
        assert!(limited.to_string().ends_with(", for 1500 ms more"));
        assert_eq!(
            lunarlight_said::Says::said(&refused).json(),
            concat!(
                r#"{"id":"gateway.part.said","arguments":{"what":{"id":"gateway.part.status","#,
                r#""arguments":{"what":{"id":"gateway.reason.refused","arguments":{}},"#,
                r#""status":200}},"said":null}}"#
            )
        );
        assert_eq!(
            lunarlight_said::Says::said(&limited).json(),
            concat!(
                r#"{"id":"gateway.part.wait","arguments":{"what":"#,
                r#"{"id":"gateway.reason.limited","arguments":{}},"millis":1500}}"#
            )
        );
        assert_eq!(
            lunarlight_said::Says::said(&unreadable).id(),
            "gateway.part.at"
        );
        assert_eq!(
            lunarlight_said::Says::said(&closed).id(),
            "gateway.part.code"
        );

        let plain = Error::new(Reason::NotReady);
        assert_eq!(
            (
                plain.offset(),
                plain.code(),
                plain.status(),
                plain.retry_after()
            ),
            (None, None, None, None)
        );
        let boxed: Box<dyn std::error::Error> = Box::new(plain);
        assert!(boxed.source().is_none());
    }
}
