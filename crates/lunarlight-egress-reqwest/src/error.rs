//! What reqwest says went wrong, said without a URL.

use std::error::Error as _;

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
