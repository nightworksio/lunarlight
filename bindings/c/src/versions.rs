//! The components a build of the library carries.

/// The components this build carries, by name, each with its version, as
/// JSON: `{ "redact": "0.1.0", … }`.
///
/// They are named from this crate's own features: a build of the whole
/// workspace turns on in the bridge whatever any crate of it asks for, and
/// the library carries no more than its features say.
#[must_use]
pub fn versions() -> String {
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
