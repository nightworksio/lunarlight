//! What reqwest says went wrong, said without a URL, and how far a request
//! it went wrong for got.

use std::error::Error as _;

use lunarlight_http::UnansweredKind;
use lunarlight_native::BuildError;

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

/// How far a request got that was not answered, and why.
pub(crate) type Failure = (UnansweredKind, String);

/// The failure `error` is, from reqwest's account of it.
pub(crate) fn failure(error: reqwest::Error) -> Failure {
    (unanswered(&error), reason(error))
}

/// How far a request got that failed with `error`. Whether it connected is
/// asked before whether it ran out of time, because a connection that took
/// too long to open carried nothing.
fn unanswered(error: &reqwest::Error) -> UnansweredKind {
    if error.is_builder() {
        UnansweredKind::Refused
    } else if error.is_connect() {
        UnansweredKind::Unconnected
    } else if error.is_timeout() {
        UnansweredKind::TimedOut
    } else {
        UnansweredKind::Broken
    }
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
        let Some(BuildError::Unmade { reason }) = refused else {
            panic!("the client was built, or refused as another error: {refused:?}");
        };
        assert_eq!(
            reason,
            "builder error: Unknown TLS backend passed to `use_preconfigured_tls`"
        );
    }
}
