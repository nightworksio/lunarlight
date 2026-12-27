//! What a host answers in its application's place.

use std::fmt;

use http::StatusCode;

use crate::answer::{Response, empty};

/// Why a host answers a request in its application's place.
///
/// A host hands each request to its application, and answers one itself
/// only where it cannot: the application is not there to answer, the
/// request cannot be handed to it, or the host cannot carry its answer on.
/// Every host answers each of these alike, with its status alone and no
/// body, so that a client meets the same answer wherever the application
/// runs. It names no value of the request, so a host writes it whole to its
/// log, beside what it knows of why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unserved {
    /// The application could not be built: its host's configuration could
    /// not be read, its context's ports could not be made, or a route could
    /// not be added. `503`: nothing of the request was looked at, and a
    /// host that is mended answers it.
    Unbuilt,
    /// A step of the application's start failed. `503`, as for one that
    /// was not built.
    Unstarted,
    /// The request cannot be handed to the application: its head is no
    /// request the `http` crate holds, or its body broke off before it was
    /// read. `400`.
    Unread,
    /// The application's start or its answer waited for what nothing on
    /// its host wakes: its own fault, which asking again does not mend.
    /// `500`.
    Waited,
    /// The answer holds a stream of events or a WebSocket open, and its host
    /// holds as many as it may: one more would keep a place that requests
    /// answered at once need. `503`: asked again once one has ended, it is
    /// answered.
    Crowded,
    /// The client the request came from holds as many places of its host as
    /// one client may. `429`, RFC 6585's for one that asked too much: once
    /// one of its own has ended it is answered, and every other client is
    /// meanwhile.
    Crowding,
}

impl Unserved {
    /// Its kind, in `snake_case`: what a caller matches on, whatever the
    /// message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unbuilt => "unbuilt",
            Self::Unstarted => "unstarted",
            Self::Unread => "unread",
            Self::Waited => "waited",
            Self::Crowded => "crowded",
            Self::Crowding => "crowding",
        }
    }

    /// The status the request is answered with.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        match self {
            Self::Unbuilt | Self::Unstarted | Self::Crowded => StatusCode::SERVICE_UNAVAILABLE,
            Self::Unread => StatusCode::BAD_REQUEST,
            Self::Crowding => StatusCode::TOO_MANY_REQUESTS,
            Self::Waited => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// The response the request is answered with: its status, and no body.
    #[must_use]
    pub fn response(&self) -> Response {
        empty(self.status())
    }
}

/// What happened, as a host's line says it.
impl fmt::Display for Unserved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unbuilt => "the application could not be built",
            Self::Unstarted => "the application did not start",
            Self::Unread => "the request could not be read",
            Self::Waited => "the application waited for what nothing on its host wakes",
            Self::Crowded => "the host holds as many connections open as it may",
            Self::Crowding => "the client holds as many places of the host as one may",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_answered_alike_with_its_status_and_no_body() {
        for (unserved, kind, status, said) in [
            (
                Unserved::Unbuilt,
                "unbuilt",
                503,
                "the application could not be built",
            ),
            (
                Unserved::Unstarted,
                "unstarted",
                503,
                "the application did not start",
            ),
            (
                Unserved::Unread,
                "unread",
                400,
                "the request could not be read",
            ),
            (
                Unserved::Waited,
                "waited",
                500,
                "the application waited for what nothing on its host wakes",
            ),
            (
                Unserved::Crowded,
                "crowded",
                503,
                "the host holds as many connections open as it may",
            ),
            (
                Unserved::Crowding,
                "crowding",
                429,
                "the client holds as many places of the host as one may",
            ),
        ] {
            assert_eq!(unserved.kind(), kind);
            assert_eq!(unserved.status().as_u16(), status, "{kind}");
            assert_eq!(unserved.to_string(), said);
            let response = unserved.response();
            assert_eq!(response.status().as_u16(), status, "{kind}");
            assert_eq!(response.body(), b"");
            assert!(response.headers().is_empty());
        }
    }
}
