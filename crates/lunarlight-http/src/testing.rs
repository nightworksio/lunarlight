//! What the tests of more than one module share.

use std::future::Future;

use lunarlight_secret::SecretText;

/// What `future` answers, for a future that answers at once, as every fake
/// in this crate's tests does: nothing waits, so no runtime is brought in to
/// wait for it.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    lunarlight_testkit::answered(future).unwrap()
}

/// A stand-in for a credential, assembled rather than written out so no
/// value that reads as one sits in this source.
pub(crate) fn a_credential() -> String {
    ["hunter", "2"].concat()
}

/// What a read value holds, where there is one, for a test to compare.
pub(crate) fn exposed(value: Option<&SecretText>) -> Option<String> {
    value.map(|value| value.expose().to_string())
}
