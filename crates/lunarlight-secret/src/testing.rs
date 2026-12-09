//! What the tests of more than one module share.

use std::future::Future;

/// What `future` answers, for a future that answers at once, as every one
/// in this crate does: nothing here waits, so no runtime is brought in to
/// wait for it.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    lunarlight_testkit::answered(future).unwrap()
}

/// A stand-in for a credential, assembled rather than written out so no
/// value that reads as one sits in this source.
pub(crate) fn a_credential() -> String {
    ["abcdef", "1234", "567890"].concat()
}
