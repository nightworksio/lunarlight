//! Why a request is answered in the application's place.

use std::fmt;

use lunarlight_moth::handover::{HandoverError, Sent};

/// Why a host over Fetch answers a request itself: the application is not
/// there to answer it, it cannot be handed the request, or it answered with
/// a connection the host does not hold.
///
/// It names no value of the request, so it is written whole to the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unserved {
    /// The application could not be built, or did not start; what failed
    /// was logged by the start.
    Unstarted,
    /// The request's head cannot be held as an `http` request.
    Head(HandoverError),
    /// The application answered with a connection the host would not, or
    /// could not, hold: a WebSocket, which Fetch has no way to take.
    Unheld,
}

impl Unserved {
    /// What every host answers alike, where it is one of those: an
    /// application that is not there to answer, and a request it cannot be
    /// handed.
    #[must_use]
    pub const fn common(&self) -> Option<lunarlight_moth::Unserved> {
        match self {
            Self::Unstarted => Some(lunarlight_moth::Unserved::Unstarted),
            Self::Head(_) => Some(lunarlight_moth::Unserved::Unread),
            Self::Unheld => None,
        }
    }

    /// The status it is answered with: what every host answers where it
    /// is one of [`common`](Self::common)'s, `503` and `400`, and `500` for
    /// a connection that is not held.
    #[must_use]
    pub const fn status(&self) -> u16 {
        match self.common() {
            Some(common) => common.status().as_u16(),
            None => 500,
        }
    }

    /// The response it is answered with: its status, and no body.
    #[must_use]
    pub const fn sent(&self) -> Sent {
        Sent {
            status: self.status(),
            fields: Vec::new(),
            body: None,
        }
    }
}

impl fmt::Display for Unserved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unstarted => f.write_str("the application is not started"),
            Self::Head(unreceived) => unreceived.fmt(f),
            Self::Unheld => {
                f.write_str("the connection the application answered with was not held")
            }
        }
    }
}

#[cfg(test)]
mod tests;
