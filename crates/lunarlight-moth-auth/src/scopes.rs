//! The scopes a route needs of the credential it is called with.

/// The scopes a route needs of the credential it is called with, as a type
/// of the application's: `()` needs none.
///
/// A route names them where it takes its credential, so what a client is
/// told it lacks is what the route asks.
///
/// ```
/// use lunarlight_moth_auth::{AccessKey, Scopes};
///
/// /// What writing a note needs.
/// struct Writes;
///
/// impl Scopes for Writes {
///     const SCOPES: &[&str] = &["notes:write"];
/// }
///
/// async fn write(key: AccessKey<Writes>) -> String {
///     key.subject().to_owned()
/// }
/// # drop(write);
/// ```
pub trait Scopes {
    /// Each scope that is needed, as OAuth writes one (RFC 6749, section
    /// 3.3): `notes:write`.
    const SCOPES: &[&str];
}

impl Scopes for () {
    const SCOPES: &[&str] = &[];
}
