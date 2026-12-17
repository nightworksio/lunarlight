//! `Lunarlight\Http\Authorization`, the credentials a request carries, read
//! as a service reads them, and `Credential`, a token or a key a header
//! carries as it is written.
//!
//! Both hold a credential, so each part of one is a `Secret`, a dump shows
//! the scheme and the names of the parameters alone, neither has a
//! string, and neither can be serialised.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};

use super::refusal::Refusal as _;
use super::{CredentialError, Headers, held, listed, secret, secret_text, text_from};
use crate::failure;
use crate::secret::{Secret, SecretText};
use crate::thrown::made_by_factories;

/// The credentials of an `Authorization` (RFC 9110, section 11.6.2): a
/// scheme, matched in any case, and a token68 or parameters, each a
/// `Secret`. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Authorization")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Authorization(Option<lunarlight_http::Authorization>);

#[php_impl]
impl Authorization {
    /// The most bytes of a value that is read.
    const MOST_BYTES: i64 = 16 << 10;

    /// The most parameters of a value that is read.
    const MOST_PARAMETERS: i64 = 16;

    /// The credentials `value` writes, or `null` where it writes none.
    #[php(sensitive(value))]
    pub fn parse(value: &str) -> Option<Self> {
        lunarlight_http::Authorization::parse(value).map(|read| Self(Some(read)))
    }

    /// The credentials of the one `Authorization` of `headers`, or `null`
    /// where there is none, more than one, or one that writes none.
    pub fn read(headers: &Headers) -> Option<Self> {
        lunarlight_http::Authorization::read(&headers.0).map(|read| Self(Some(read)))
    }

    /// The `Basic` value of `user` and `password`, or `null` where the user
    /// holds a colon or either a control character, which no service reads
    /// back as they were given.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the password is not UTF-8.
    #[php(sensitive(user, password))]
    pub fn basic_header(user: &str, password: &Secret) -> Result<Option<SecretText>, PhpException> {
        Ok(lunarlight_http::Authorization::basic_header(user, &password.text()?).map(secret_text))
    }

    /// The scheme, as written.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_scheme(&self) -> Result<String, PhpException> {
        text_from(self.0.as_ref(), lunarlight_http::Authorization::scheme)
    }

    /// Whether the scheme is `scheme`, in any case.
    ///
    /// # Errors
    ///
    /// As `scheme`.
    pub fn is(&self, scheme: &str) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.is(scheme))
    }

    /// The token68, or `null` where the credentials are parameters.
    ///
    /// # Errors
    ///
    /// As `scheme`.
    pub fn token68(&self) -> Result<Option<Zval>, PhpException> {
        Ok(held(self.0.as_ref())?.token68().map(secret))
    }

    /// The value of the parameter `name`, in any case, or `null`.
    ///
    /// # Errors
    ///
    /// As `scheme`.
    pub fn parameter(&self, name: &str) -> Result<Option<Zval>, PhpException> {
        Ok(held(self.0.as_ref())?.parameter(name).map(secret))
    }

    /// Each parameter, its name in lower case and its value, in order.
    ///
    /// # Errors
    ///
    /// As `scheme`, and memory for the list.
    pub fn parameters(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        listed(
            held(self.0.as_ref())?
                .parameters()
                .map(|(name, value)| (name.clone(), secret(value))),
        )
    }

    /// The token of a `Bearer`, or `null` for any other scheme.
    ///
    /// # Errors
    ///
    /// As `scheme`.
    pub fn bearer(&self) -> Result<Option<Zval>, PhpException> {
        Ok(held(self.0.as_ref())?.bearer().map(secret))
    }

    /// The user and the password of a `Basic`, or `null` for any other
    /// scheme, or one whose token68 is not the two.
    ///
    /// # Errors
    ///
    /// As `scheme`.
    pub fn basic(&self) -> Result<Option<Vec<Zval>>, PhpException> {
        Ok(held(self.0.as_ref())?
            .basic()
            .map(|(user, password)| vec![secret(&user), secret(&password)]))
    }

    /// What a dump shows of them: the scheme and the names of the
    /// parameters, and nothing they hold.
    ///
    /// # Errors
    ///
    /// As `scheme`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let read = held(self.0.as_ref())?;
        let mut shown = ZendHashTable::new();
        shown.insert("scheme", read.scheme())?;
        let names: Vec<String> = read.parameters().map(|(name, _)| name.clone()).collect();
        shown.insert("parameters", names)?;
        Ok(shown)
    }
}

/// A token or a key a header carries as it is, checked when it is given:
/// printable ASCII and spaces, with no space at an end, so no line end it
/// was read with cuts its header short. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Credential")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct HeaderCredential(pub(crate) Option<lunarlight_http::Credential>);

#[php_impl]
impl HeaderCredential {
    /// `credential`, where a header can carry it as it is.
    ///
    /// # Errors
    ///
    /// A `CredentialError` naming the fault and its byte, and a
    /// `ValueError` where the secret is not UTF-8.
    #[php(sensitive(credential))]
    pub fn of(credential: &Secret) -> Result<Self, PhpException> {
        lunarlight_http::Credential::new(credential.text()?)
            .map(|held| Self(Some(held)))
            .map_err(CredentialError::thrown)
    }

    /// The header value that is the credential alone, such as an API
    /// key's.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn value(&self) -> Result<SecretText, PhpException> {
        Ok(secret_text(held(self.0.as_ref())?.value()))
    }

    /// The header value of the credential under `scheme`, such as `Bearer`:
    /// the scheme, a space and the credential.
    ///
    /// # Errors
    ///
    /// As `value()`, and a `ValueError` where `scheme` is no token of RFC
    /// 9110, which no header reads as a scheme.
    pub fn under(&self, scheme: &str) -> Result<SecretText, PhpException> {
        let credential = held(self.0.as_ref())?;
        if !lunarlight_http::is_token(scheme) {
            return Err(failure::value_error("a scheme is a token of RFC 9110"));
        }
        Ok(secret_text(
            lunarlight_secret::SecretText::plain(format!("{scheme} "))
                .and_secret(credential.secret().clone()),
        ))
    }

    /// The credential, for the caller that sends it otherwise than in a
    /// header.
    ///
    /// # Errors
    ///
    /// As `value()`.
    pub fn secret(&self) -> Result<Zval, PhpException> {
        Ok(secret(held(self.0.as_ref())?.secret()))
    }

    /// What a dump shows of it: its redaction.
    ///
    /// # Errors
    ///
    /// As `value()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("credential", held(self.0.as_ref())?.value().redacted())?;
        Ok(shown)
    }
}
