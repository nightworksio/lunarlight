//! Why a request is answered in the application's place.

use std::fmt;

use crate::incoming::Unread;
use crate::outgoing::Outgoing;

/// Why the host answers a request itself: the application is not there to
/// answer it, it cannot be handed the request, or the Worker's own
/// configuration does not hold what the request is sent through.
///
/// It names no value of the request, so it is written whole to the
/// Worker's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unserved {
    /// The application could not be built, or did not start; what failed
    /// was logged by the start.
    Unstarted,
    /// The request's head cannot be held as an `http` request.
    Head(Unread),
    /// The request's body broke off before it was read.
    Body,
    /// The binding a request is sent on through is not one the Worker
    /// has, by its name in the Worker's configuration.
    Unbound(String),
    /// The Durable Object a request was sent on to did not answer it.
    Unforwarded,
    /// A connection was asked to be opened as a WebSocket by a request
    /// that asks for no upgrade to one.
    Unupgraded,
    /// The application answered with a connection the runtime would not
    /// let the Worker hold.
    Unheld,
}

impl Unserved {
    /// What every host answers alike, where it is one of those: an
    /// application that is not there to answer, and a request it cannot be
    /// handed.
    pub(crate) const fn common(&self) -> Option<lunarlight_moth::Unserved> {
        match self {
            Self::Unstarted => Some(lunarlight_moth::Unserved::Unstarted),
            Self::Head(_) | Self::Body => Some(lunarlight_moth::Unserved::Unread),
            Self::Unbound(_) | Self::Unforwarded | Self::Unupgraded | Self::Unheld => None,
        }
    }

    /// The status it is answered with: what every host answers where it
    /// is one of [`common`](Self::common)'s, `503` and `400`; `426` for a
    /// WebSocket asked for without its upgrade, and `500` for a Worker
    /// whose configuration lacks what it sends a request through.
    pub(crate) const fn status(&self) -> u16 {
        match (self.common(), self) {
            (Some(common), _) => common.status().as_u16(),
            (None, Self::Unupgraded) => 426,
            (None, _) => 500,
        }
    }

    /// The response it is answered with: its status, and no body; a `426`
    /// names the upgrade it asks for, as HTTP has it do.
    pub(crate) fn outgoing(&self) -> Outgoing {
        let headers = match self {
            Self::Unupgraded => vec![("upgrade".to_owned(), "websocket".to_owned())],
            _ => Vec::new(),
        };
        Outgoing {
            status: self.status(),
            headers,
            body: None,
        }
    }
}

impl fmt::Display for Unserved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unstarted => f.write_str("the application is not started"),
            Self::Head(unread) => unread.fmt(f),
            Self::Body => f.write_str("the request's body broke off before it was read"),
            Self::Unbound(name) => write!(f, "the Worker has no binding `{name}`"),
            Self::Unforwarded => {
                f.write_str("the Durable Object the request was sent on to did not answer it")
            }
            Self::Unupgraded => {
                f.write_str("a WebSocket was opened for a request that asks for no upgrade")
            }
            Self::Unheld => {
                f.write_str("the connection the application answered with was not held")
            }
        }
    }
}

#[cfg(test)]
mod tests;
