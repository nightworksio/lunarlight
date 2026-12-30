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
    lunarlight_bridge::versions_of(&[
        #[cfg(feature = "cassette")]
        "cassette",
        #[cfg(feature = "cloudevents")]
        "cloudevents",
        #[cfg(feature = "doctor")]
        "doctor",
        #[cfg(feature = "egress")]
        "egress",
        #[cfg(feature = "hls")]
        "hls",
        #[cfg(feature = "http")]
        "http",
        #[cfg(feature = "locale")]
        "locale",
        #[cfg(feature = "messageformat")]
        "messageformat",
        #[cfg(feature = "messageformat-dates")]
        "messageformat-dates",
        #[cfg(feature = "messageformat-lists")]
        "messageformat-lists",
        #[cfg(feature = "messageformat-numbers")]
        "messageformat-numbers",
        #[cfg(feature = "openid")]
        "openid",
        #[cfg(feature = "problem")]
        "problem",
        #[cfg(feature = "redact")]
        "redact",
        #[cfg(feature = "schedule")]
        "schedule",
        #[cfg(feature = "secret")]
        "secret",
        #[cfg(feature = "session")]
        "session",
        #[cfg(feature = "statement")]
        "statement",
        #[cfg(feature = "token")]
        "token",
        #[cfg(feature = "trace")]
        "trace",
        #[cfg(feature = "webauthn")]
        "webauthn",
        #[cfg(feature = "webhook")]
        "webhook",
        #[cfg(feature = "webhook-id-token")]
        "webhook-id-token",
        #[cfg(feature = "webhook-sign")]
        "webhook-sign",
        #[cfg(feature = "zones")]
        "zones",
    ])
}
