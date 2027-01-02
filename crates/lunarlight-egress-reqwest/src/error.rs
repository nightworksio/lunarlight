//! What reqwest says went wrong, said without a URL, and how far a request
//! it went wrong for got.

use std::error::Error as _;

use lunarlight_egress::Failed;
use lunarlight_http::{UnansweredKind, UnconnectedKind};
use lunarlight_native::{BuildError, unconnected};

/// Why the client could not be built, as reqwest says it, without any URL.
pub(crate) fn unmade(error: reqwest::Error) -> BuildError {
    BuildError::Unmade {
        reason: reason(error),
    }
}

/// The client's account of `error`, every cause of it, without the URL: a
/// secret in a URL is percent-encoded there, and would not be recognised as
/// the one to take out.
pub(crate) fn reason(error: reqwest::Error) -> String {
    let error = error.without_url();
    let mut reason = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        reason = format!("{reason}: {cause}");
        source = cause.source();
    }
    reason
}

/// The failure `error` is, from reqwest's account of it. Whether it
/// connected is asked before whether it ran out of time, because a
/// connection that took too long to open carried nothing.
pub(crate) fn failure(error: reqwest::Error) -> Failed {
    if error.is_connect() {
        // reqwest's own clock over a connection is no error of the system's.
        let why = if error.is_timeout() {
            UnconnectedKind::TimedOut
        } else {
            unconnected(&error)
        };
        return Failed::Unconnected(why, reason(error));
    }
    let unanswered = if error.is_builder() {
        UnansweredKind::Refused
    } else if error.is_timeout() {
        UnansweredKind::TimedOut
    } else {
        UnansweredKind::Broken
    };
    Failed::Ended(unanswered, reason(error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_reqwest_cannot_build_is_unmade_by_its_account_and_every_cause() {
        // A TLS configuration of no backend reqwest knows is refused as the
        // client is built.
        let refused = reqwest::Client::builder()
            .use_preconfigured_tls(())
            .build()
            .err()
            .map(unmade);
        assert_eq!(
            refused,
            Some(BuildError::Unmade {
                reason: "builder error: Unknown TLS backend passed to `use_preconfigured_tls`"
                    .to_owned(),
            })
        );
    }
}
