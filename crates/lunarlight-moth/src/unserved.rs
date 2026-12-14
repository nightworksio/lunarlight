//! What a host answers in its application's place.

use std::fmt;

use http::StatusCode;

use crate::answer::{Response, empty};

/// Why a host answers a request in its application's place.
///
/// A host hands each request to its application, and answers one itself
/// only where it cannot: the application is not there to answer, or the
/// request cannot be handed to it. Every host answers each of these alike,
/// with its status alone and no body, so that a client meets the same
/// answer wherever the application runs. It names no value of the request,
/// so a host writes it whole to its log, beside what it knows of why.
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
        }
    }

    /// The status the request is answered with.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        match self {
            Self::Unbuilt | Self::Unstarted => StatusCode::SERVICE_UNAVAILABLE,
            Self::Unread => StatusCode::BAD_REQUEST,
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
        ] {
            assert_eq!(unserved.kind(), kind);
            assert_eq!(unserved.status().as_u16(), status, "{kind}");
            assert_eq!(unserved.to_string(), said);
            let response = unserved.response();
            assert_eq!(response.status().as_u16(), status, "{kind}");
            assert!(response.body().is_empty());
            assert!(response.headers().is_empty());
        }
    }
}
