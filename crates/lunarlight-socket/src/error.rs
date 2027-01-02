//! Why a connection failed.

use std::fmt;

use lunarlight_http::{HttpError, UnansweredKind, UnconnectedKind};
use lunarlight_said::Message;
use lunarlight_secret::{Misdirected, SecretText};

use crate::messages;

/// Why a connection could not be made, or failed once it was.
///
/// How far it got is told in the words a request's failure is told in, an
/// [`UnansweredKind`], so a caller decides alike whether to try again. Its
/// place is the dial's host and port or the handshake's URL, without its
/// credentials, and its reason passes through [`HttpError::new`], which takes
/// out each secret of the place and whatever else reads as a credential.
///
/// A request sent over a connection that failed fails with it, as the
/// [`HttpError`] it converts into.
///
/// ```
/// use lunarlight_http::UnansweredKind;
/// use lunarlight_socket::SocketError;
///
/// let place = "wss://chat.example/live?ticket=t-1".into();
/// let error = SocketError::new(UnansweredKind::Broken, &place, "it ended without a close");
/// assert_eq!(error.kind(), "broken");
/// assert_eq!(
///     error.to_string(),
///     "wss://chat.example/live?[REDACTED] broke off: it ended without a close"
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocketError(HttpError);

impl SocketError {
    /// The connection to `place` failed, as `unanswered` says and for the
    /// `reason` whoever made it gives.
    #[must_use]
    pub fn new(unanswered: UnansweredKind, place: &SecretText, reason: impl fmt::Display) -> Self {
        Self(HttpError::new(unanswered, place, reason))
    }

    /// No connection to `place` was made, as `why` tells the caller and for
    /// the `reason` whoever tried gives:
    /// [`Unconnected`](UnansweredKind::Unconnected).
    #[must_use]
    pub fn unconnecting(
        place: &SecretText,
        why: UnconnectedKind,
        reason: impl fmt::Display,
    ) -> Self {
        Self(HttpError::unconnecting(place, why, reason))
    }

    /// The connection to `place` was not made, because it would have taken a
    /// secret to a host the secret is not bound to, or in the clear, as
    /// `refusal` says: [`Refused`](UnansweredKind::Refused).
    #[must_use]
    pub fn misdirecting(place: &SecretText, refusal: Misdirected) -> Self {
        Self(HttpError::misdirecting(place, refusal))
    }

    /// How far it got.
    #[must_use]
    pub const fn unanswered(&self) -> UnansweredKind {
        self.0.unanswered()
    }

    /// The kind of the error, in `snake_case`: how far it got, as
    /// [`UnansweredKind::name`] says it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.0.kind()
    }

    /// Where the connection led, without its credentials.
    #[must_use]
    pub fn place(&self) -> &str {
        self.0.url()
    }

    /// The account of why, without any credential it quoted.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.0.reason()
    }

    /// Whether a connection was made before it failed.
    #[must_use]
    pub const fn connected(&self) -> bool {
        self.0.connected()
    }

    /// Why no connection was made, where that is how far it got, and nothing
    /// for every other failure.
    #[must_use]
    pub const fn unconnected(&self) -> Option<UnconnectedKind> {
        self.0.unconnected()
    }

    /// The bound secret the connection would have taken where it may not go,
    /// and the host, where that is why it was not made.
    #[must_use]
    pub fn misdirected(&self) -> Option<&Misdirected> {
        self.0.misdirected()
    }

    fn message(&self) -> Message<'_> {
        let (place, reason) = (self.place(), self.reason());
        match self.unanswered() {
            UnansweredKind::Refused => messages::connection_refused(place, reason),
            UnansweredKind::Unconnected => messages::connection_unconnected(place, reason),
            UnansweredKind::Broken => messages::connection_broken(place, reason),
            UnansweredKind::TimedOut => messages::connection_timed_out(place, reason),
            // What no client sends, and whatever a later kind refuses.
            _ => messages::connection_unsendable(place, reason),
        }
    }
}

lunarlight_said::says!(SocketError);

impl std::error::Error for SocketError {}

/// A request over a connection that failed went unanswered as the connection
/// did.
impl From<SocketError> for HttpError {
    fn from(error: SocketError) -> Self {
        error.0
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    fn place() -> SecretText {
        SecretText::plain("mail.example:587")
    }

    #[test]
    fn each_way_it_fails_is_said_and_read_by_its_id() {
        for (kind, said) in [
            (
                UnansweredKind::Unsendable,
                "mail.example:587 cannot be opened as it is written: so",
            ),
            (
                UnansweredKind::Refused,
                "mail.example:587 may not be reached: so",
            ),
            (
                UnansweredKind::Unconnected,
                "mail.example:587 could not be reached: so",
            ),
            (UnansweredKind::Broken, "mail.example:587 broke off: so"),
            (
                UnansweredKind::TimedOut,
                "mail.example:587 did not answer in time: so",
            ),
        ] {
            let error = SocketError::new(kind, &place(), "so");
            assert_eq!(error.to_string(), said);
            assert_eq!(error.unanswered(), kind);
            assert_eq!(error.kind(), kind.name());
            assert_eq!(error.connected(), kind.connected());
            assert_eq!((error.place(), error.reason()), ("mail.example:587", "so"));
            assert_eq!(error.misdirected(), None);
            assert_eq!(
                error.said().json(),
                format!(
                    r#"{{"id":"socket.connection.{}","arguments":{{"place":null,"reason":null}}}}"#,
                    kind.name()
                )
            );
            assert_eq!(
                HttpError::from(error),
                HttpError::new(kind, &place(), "so"),
                "a request over it fails as it did"
            );
        }
    }

    #[test]
    fn why_none_was_made_is_kept() {
        let error = SocketError::unconnecting(&place(), UnconnectedKind::Untrusted, "no");
        assert_eq!(error.unanswered(), UnansweredKind::Unconnected);
        assert_eq!(error.unconnected(), Some(UnconnectedKind::Untrusted));
        let broken = SocketError::new(UnansweredKind::Broken, &place(), "no");
        assert_eq!(broken.unconnected(), None);
    }

    #[test]
    fn a_secret_that_may_not_go_there_is_named() {
        let bound = lunarlight_secret::Bound::new(["chat.example"]).unwrap();
        let secret = lunarlight_secret::Secret::<String>::named("ticket", "t-1").bound_to(bound);
        let refused = secret.misdirected(Some("mail.example"), true).unwrap();
        let error = SocketError::misdirecting(&place(), refused.clone());
        assert_eq!(error.unanswered(), UnansweredKind::Refused);
        assert_eq!(error.misdirected(), Some(&refused));
        assert!(!format!("{error:?}").contains("t-1"), "{error:?}");
    }
}
