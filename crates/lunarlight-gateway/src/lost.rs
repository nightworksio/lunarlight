//! Why a session lost a connection, or did not have one, and waits before
//! it connects again.

use lunarlight_http::HttpError;
use lunarlight_said::Message;
use lunarlight_socket::SocketError;
use lunarlight_withheld::Quoted;

use crate::messages;

/// Why a session lost a connection, or did not have the one it asked for,
/// and waits before it connects again.
///
/// A session that only waits says nothing a person can act on: a doctor
/// that checks the bot can reach its platform would see a session that is
/// never taken up and could only say it was not in time, and a server's
/// log would hold the waits and not their causes. So each wait comes with
/// what led to it, and what the socket or the request came to where that
/// was the cause. Neither shows anything that reads as a credential: each
/// error redacts its address's query, and Slack's error code is a short word.
///
/// A session is told only that a connection ended, with its close code
/// where it had one, so a session alone says [`Closed`](Self::Closed) for
/// a socket that could not be opened or broke off too. A driver, which
/// opens the socket itself, says which it was.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Lost {
    /// The socket could not be opened, as the error says.
    Unopened(SocketError),
    /// The socket broke off: receiving or sending on it failed, as the
    /// error says.
    BrokeOff(SocketError),
    /// The connection ended, with this close code where it had one.
    Closed(Option<u16>),
    /// The socket said nothing, and nothing either once it was pinged.
    Silent,
    /// The platform did not greet the connection in time.
    Ungreeted,
    /// Discord did not acknowledge a beat before the next was due.
    Unacknowledged,
    /// The platform asked the session to connect again: Discord's opcode 7,
    /// or Slack's `disconnect`.
    Asked,
    /// Discord said the session is invalid, its opcode 9.
    Invalid,
    /// The request for a Slack connection went unanswered, as the error
    /// says.
    Unanswered(HttpError),
    /// Slack answered the request for a connection with no address it
    /// could be had at: with this status, and the error code Slack named,
    /// where it named one as a short word.
    Unaddressed {
        /// The status Slack answered with.
        status: u16,
        /// The error code Slack named.
        said: Option<Quoted>,
    },
}

impl Lost {
    /// Every kind's name, in the order of the variants: the same in every
    /// language.
    pub const KINDS: [&str; 10] = [
        "unopened",
        "broke_off",
        "closed",
        "silent",
        "ungreeted",
        "unacknowledged",
        "asked",
        "invalid",
        "unanswered",
        "unaddressed",
    ];

    /// Its kind's name, in `snake_case`, one of [`KINDS`](Self::KINDS).
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unopened(_) => "unopened",
            Self::BrokeOff(_) => "broke_off",
            Self::Closed(_) => "closed",
            Self::Silent => "silent",
            Self::Ungreeted => "ungreeted",
            Self::Unacknowledged => "unacknowledged",
            Self::Asked => "asked",
            Self::Invalid => "invalid",
            Self::Unanswered(_) => "unanswered",
            Self::Unaddressed { .. } => "unaddressed",
        }
    }

    /// The close code the connection ended with, for
    /// [`Closed`](Self::Closed).
    #[must_use]
    pub const fn code(&self) -> Option<u16> {
        match self {
            Self::Closed(code) => *code,
            _ => None,
        }
    }

    /// What the socket came to, where that was the cause.
    #[must_use]
    pub const fn connection(&self) -> Option<&SocketError> {
        match self {
            Self::Unopened(error) | Self::BrokeOff(error) => Some(error),
            _ => None,
        }
    }

    /// What the request for a Slack connection came to, where that was the
    /// cause.
    #[must_use]
    pub const fn unanswered(&self) -> Option<&HttpError> {
        match self {
            Self::Unanswered(error) => Some(error),
            _ => None,
        }
    }
}

impl Lost {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Unopened(error) => messages::lost_unopened(error),
            Self::BrokeOff(error) => messages::lost_broke_off(error),
            Self::Closed(Some(code)) => messages::lost_closed(*code),
            Self::Closed(None) => messages::lost_ended(),
            Self::Silent => messages::lost_silent(),
            Self::Ungreeted => messages::lost_ungreeted(),
            Self::Unacknowledged => messages::lost_unacknowledged(),
            Self::Asked => messages::lost_asked(),
            Self::Invalid => messages::lost_invalid(),
            Self::Unanswered(error) => messages::lost_unanswered(error),
            Self::Unaddressed {
                status,
                said: Some(said),
            } => messages::lost_unaddressed_saying(*status, said.as_str()),
            Self::Unaddressed { status, said: None } => messages::lost_unaddressed(*status),
        }
    }
}

lunarlight_said::says!(Lost);

#[cfg(test)]
mod tests {
    use lunarlight_http::UnansweredKind;
    use lunarlight_secret::SecretText;

    use super::*;

    fn failed(kind: UnansweredKind) -> HttpError {
        HttpError::new(
            kind,
            &SecretText::plain("wss://a.example/link/?ticket=t-1"),
            "refused",
        )
    }

    #[test]
    fn each_kind_is_named_once_and_says_what_it_holds() {
        let error = failed(UnansweredKind::Unconnected);
        let socket = SocketError::new(
            UnansweredKind::Unconnected,
            &SecretText::plain("wss://a.example/link/?ticket=t-1"),
            "refused",
        );
        let all = [
            Lost::Unopened(socket.clone()),
            Lost::BrokeOff(socket.clone()),
            Lost::Closed(Some(4000)),
            Lost::Silent,
            Lost::Ungreeted,
            Lost::Unacknowledged,
            Lost::Asked,
            Lost::Invalid,
            Lost::Unanswered(error.clone()),
            Lost::Unaddressed {
                status: 200,
                said: Some(Quoted::new("ratelimited")),
            },
        ];
        let kinds: Vec<&str> = all.iter().map(Lost::kind).collect();
        assert_eq!(kinds, Lost::KINDS);
        let ids: Vec<String> = all
            .iter()
            .map(|lost| lunarlight_said::Says::said(lost).id().to_owned())
            .collect();
        assert_eq!(
            ids,
            [
                "gateway.lost.unopened",
                "gateway.lost.broke_off",
                "gateway.lost.closed",
                "gateway.lost.silent",
                "gateway.lost.ungreeted",
                "gateway.lost.unacknowledged",
                "gateway.lost.asked",
                "gateway.lost.invalid",
                "gateway.lost.unanswered",
                "gateway.lost.unaddressed_saying",
            ]
        );
        let sayings: std::collections::BTreeSet<String> =
            all.iter().map(ToString::to_string).collect();
        assert_eq!(sayings.len(), all.len());
        for lost in &all {
            assert!(!lost.to_string().contains("t-1"), "{lost}");
            assert!(!format!("{lost:?}").contains("t-1"), "{lost:?}");
        }
        assert_eq!(
            all.iter().map(Lost::code).collect::<Vec<_>>(),
            [
                None,
                None,
                Some(4000),
                None,
                None,
                None,
                None,
                None,
                None,
                None
            ]
        );
        for (at, lost) in all.iter().enumerate() {
            assert_eq!(lost.connection(), (at < 2).then_some(&socket), "{lost}");
            assert_eq!(lost.unanswered(), (at == 8).then_some(&error), "{lost}");
        }
        assert_eq!(Lost::Closed(None).to_string(), "the connection ended");
        assert_eq!(
            lunarlight_said::Says::said(&Lost::Closed(None)).id(),
            "gateway.lost.ended"
        );
        assert_eq!(
            lunarlight_said::Says::said(&all[9]).json(),
            r#"{"id":"gateway.lost.unaddressed_saying","arguments":{"status":200,"said":null}}"#
        );
        assert_eq!(
            Lost::Unaddressed {
                status: 503,
                said: None
            }
            .to_string(),
            "the request for a connection was answered with status 503 and no address"
        );
        assert_eq!(
            all[9].to_string(),
            "the request for a connection was answered with status 200, saying ratelimited, and no address"
        );
    }
}
