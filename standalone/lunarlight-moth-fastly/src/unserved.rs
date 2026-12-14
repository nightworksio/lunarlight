//! Why a request is answered in the application's place.

use std::fmt;

use http::StatusCode;
use lunarlight_moth::{Response, StartError};

/// Why the host answers a request itself: the application could not be
/// built or started, could not be handed the request, or waited for what
/// nothing on this host wakes.
///
/// It names no value of the request, and of a start that failed only the
/// step, so it is written whole to the service's log.
#[derive(Debug)]
pub(crate) enum Unserved {
    /// The application could not be built: its context's ports could not be
    /// made, or a route could not be added.
    Unbuilt,
    /// A step of the application's start failed.
    Unstarted(StartError),
    /// The application's start waited for what nothing here wakes.
    StartWaiting,
    /// The request's URL is no URI the `http` crate reads.
    Target,
    /// The request's body broke off before it was read.
    Body,
    /// The application's answer waited for what nothing here wakes.
    AnswerWaiting,
}

impl Unserved {
    /// What every host answers alike for it, as the core says: an
    /// application that is not there to answer, a request it cannot be
    /// handed, and an application that waits on this host for ever, which
    /// is its own fault and no passing one.
    pub(crate) const fn common(&self) -> lunarlight_moth::Unserved {
        match self {
            Self::Unbuilt => lunarlight_moth::Unserved::Unbuilt,
            Self::Unstarted(_) => lunarlight_moth::Unserved::Unstarted,
            Self::Target | Self::Body => lunarlight_moth::Unserved::Unread,
            Self::StartWaiting | Self::AnswerWaiting => lunarlight_moth::Unserved::Waited,
        }
    }

    /// The status it is answered with: `503` for an application that is
    /// not there to answer, `400` for a request it cannot be handed, and
    /// `500` for an application that waits.
    pub(crate) const fn status(&self) -> StatusCode {
        self.common().status()
    }

    /// The response it is answered with: its status, and no body.
    pub(crate) fn response(&self) -> Response {
        self.common().response()
    }
}

impl fmt::Display for Unserved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unbuilt => f.write_str("the application could not be built"),
            Self::Unstarted(failed) => write!(f, "the application did not start: {failed}"),
            Self::StartWaiting => {
                f.write_str("the application's start waited for what nothing here wakes")
            }
            Self::Target => f.write_str("the request's URL is no URI the http crate reads"),
            Self::Body => f.write_str("the request's body broke off before it was read"),
            Self::AnswerWaiting => {
                f.write_str("the application's answer waited for what nothing here wakes")
            }
        }
    }
}

#[cfg(test)]
mod tests;
