//! `versions()`, the components a build of the module carries.

use pyo3::prelude::*;

/// The components this build carries, each with its version, as JSON:
/// `{ "redact": "0.1.0", … }`.
///
/// They are named from this crate's own features: the bridge may carry
/// more where a build of another crate turns them on, and the extension
/// carries no more than its features say.
#[pyfunction]
pub(crate) fn versions() -> String {
    lunarlight_bridge::versions_of(lunarlight_bridge::carried!())
}
