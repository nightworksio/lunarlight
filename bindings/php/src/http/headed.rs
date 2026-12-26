//! A header added to what is sent with headers: a request, and a socket's
//! handshake.

use ext_php_rs::exception::PhpException;
use ext_php_rs::types::Zval;
use lunarlight_secret::SecretText;

use super::{changed, header_value_of};

/// What is sent with headers its caller adds, one after another.
pub(crate) trait Headed: Clone {
    /// The same, with the header `name` of `value` added.
    fn headed(self, name: &str, value: SecretText) -> Self;
}

impl Headed for lunarlight_http::Request {
    fn headed(self, name: &str, value: SecretText) -> Self {
        self.header(name, value)
    }
}

/// A copy of `sent` with the header `name` of `value` added, a value
/// `header_value_of()` takes.
///
/// # Errors
///
/// As `header_value_of()` and `held()`.
pub(crate) fn headed<T: Headed>(
    sent: Option<&T>,
    name: &str,
    value: &Zval,
) -> Result<Option<T>, PhpException> {
    let value = header_value_of(name, value)?;
    changed(sent, |sent| sent.headed(name, value))
}
