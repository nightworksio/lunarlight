//! `Lunarlight\OAuth\Client`, the client a token is asked for by, and how
//! it proves it, over the crate's.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::secret::Secret;
use crate::thrown::never_made;

/// The client a token is asked for by: its id, and how it proves it. Which
/// proof a service takes is the service's to say, and its metadata lists
/// them as `token_endpoint_auth_methods_supported`. Its secret or its
/// assertion is a `Secret`, which no printing shows, and a secret bound to
/// hosts holds every request it is written into to them.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Client")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Client(pub(super) lunarlight_oauth::Client);

#[php_impl]
impl Client {
    /// What a client assertion is, to the token endpoint (RFC 7523,
    /// section 2.2).
    const CLIENT_ASSERTION_TYPE: &'static str = lunarlight_oauth::CLIENT_ASSERTION_TYPE;

    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// A public client, which has no secret and names itself by `id` (RFC
    /// 6749, section 3.2.1).
    pub fn public(id: &str) -> Self {
        Self(lunarlight_oauth::Client::public(id))
    }

    /// No client: the grant proves enough on its own, as a JWT-bearer
    /// grant may (RFC 7523, section 3).
    pub fn unnamed() -> Self {
        Self(lunarlight_oauth::Client::unnamed())
    }

    /// The client `id`, sending `secret` in the `Authorization` header as
    /// HTTP Basic (`client_secret_basic`). Each is form-encoded before they
    /// are joined, as RFC 6749 asks in section 2.3.1.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the secret is not UTF-8.
    #[php(sensitive(secret))]
    pub fn basic(id: &str, secret: &Secret) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_oauth::Client::basic(id, secret.text()?)))
    }

    /// The client `id`, sending `secret` in the body
    /// (`client_secret_post`).
    ///
    /// # Errors
    ///
    /// A `ValueError` where the secret is not UTF-8.
    #[php(sensitive(secret))]
    pub fn post(id: &str, secret: &Secret) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_oauth::Client::post(id, secret.text()?)))
    }

    /// The client proving itself by `assertion`, a JWT
    /// (`private_key_jwt`, `client_secret_jwt`, or a token another party
    /// issued it, which a federated credential trusts), named `id` where it
    /// names itself.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the assertion is not UTF-8.
    #[php(sensitive(assertion))]
    pub fn assertion(assertion: &Secret, id: Option<&str>) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_oauth::Client::assertion(
            id,
            assertion.text()?,
        )))
    }

    /// Its id, where it names one.
    #[php(getter)]
    pub fn get_id(&self) -> Option<String> {
        self.0.id().map(str::to_owned)
    }
}
