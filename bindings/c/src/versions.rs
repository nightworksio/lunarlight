//! The components a build of the library carries.

/// The components this build carries, by name, each with its version, as
/// JSON: `{ "redact": "0.1.0", … }`.
///
/// They are named from this crate's own features: a build of the whole
/// workspace turns on in the bridge whatever any crate of it asks for, and
/// the library carries no more than its features say.
#[must_use]
pub fn versions() -> String {
    lunarlight_bridge::versions_of(lunarlight_bridge::carried!())
}
