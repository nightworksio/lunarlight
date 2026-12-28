//! What a store says of what a forge answered.

use lunarlight_forge::Error;
use lunarlight_store::StoreError;

/// What a store kept on a forge says of the forge's `error`: unavailable
/// where it may answer otherwise later, as where nothing answered, its rate
/// limit was reached or it failed itself, and refused where it would refuse
/// again, as where a request was refused or no client sends it.
///
/// The forge's error is the store's [`source`](std::error::Error::source), so
/// a caller reads there what the kind does not say: the status, how long the
/// forge asked to be left alone, or that a token was refused. Its words quote
/// no token and no file's path.
///
/// ```
/// use lunarlight_forge::{Api, Error, Kind};
/// use lunarlight_store::FailedKind;
/// use lunarlight_store_forge::store_error;
///
/// let refused = Api::github().repository("no-owner").unwrap_err();
/// let error = store_error(refused);
/// assert_eq!(error.failed(), FailedKind::Refused);
/// let source = std::error::Error::source(&error).and_then(|source| source.downcast_ref::<Error>());
/// assert_eq!(source.map(Error::reason), Some(Kind::BadRepository));
/// ```
#[must_use]
pub fn store_error(error: Error) -> StoreError {
    let reason = error.to_string();
    let failed = if error.transient() {
        StoreError::unavailable(reason)
    } else {
        StoreError::refused(reason)
    };
    failed.with_source(error)
}

#[cfg(test)]
mod tests;
