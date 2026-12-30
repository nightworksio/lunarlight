//! `Lunarlight\OAuth\Revocation`, a token revoked at the service that
//! issued it once the client has no more use for it, and the answer read
//! (RFC 7009), over the crate's.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{Client, Encoding, OAuthError, Preview, posting};
use crate::http::{Request, Response, held};
use crate::secret::Secret;
use crate::steps::Steps;

/// The request that revokes a token at a revocation endpoint (RFC 7009,
/// section 2.1): a refresh token, an access token, or one of a type an
/// extension defines, as when its user signs out, so that none is left to
/// be stolen. It is written as a `Grant` is, and takes the same settings.
/// The token is a `Secret`, which a dump never shows.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Revocation")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Revocation(lunarlight_oauth::Revocation);

#[php_impl]
impl Revocation {
    /// The revocation of `token`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the token is not UTF-8.
    #[php(sensitive(token))]
    pub fn __construct(token: &Secret) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_oauth::Revocation::new(token.text()?)))
    }

    /// The same revocation, saying what type of token it revokes, `hint`:
    /// `access_token` or `refresh_token`, or one an extension registers.
    pub fn token_type_hint(&self, hint: &str) -> Self {
        Self(self.0.clone().token_type_hint(hint))
    }

    /// The same revocation, with the parameter `name` set to `value`: one a
    /// service asks for that RFC 7009 does not define.
    pub fn with(&self, name: &str, value: &str) -> Self {
        Self(self.0.clone().with(name, value))
    }

    /// The same revocation, written for an endpoint that may be plain
    /// `http` to any host, as `Grant::allowingHttp()` says.
    pub fn allowing_http(&self) -> Self {
        Self(posting::allowed(&self.0))
    }

    /// The same revocation, writing its body's parameters in `names`'
    /// order, as `Grant::order()` says.
    pub fn order(&self, names: Steps<'_>) -> Self {
        Self(posting::ordered(&self.0, names))
    }

    /// The same revocation, written in `encoding`.
    pub fn encoding(&self, encoding: Encoding) -> Self {
        Self(posting::encoded(&self.0, encoding))
    }

    /// The same revocation, reading no more than `bytes` of the answer, nor
    /// more than `Grant::MOST_ANSWER_BYTES`: a refusal's body is read for
    /// its code, and a success's not at all.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below zero.
    pub fn within(&self, bytes: i64) -> Result<Self, PhpException> {
        posting::within(&self.0, bytes).map(Self)
    }

    /// The same revocation, saying who sends it by its `User-Agent`,
    /// `agent`, as `Grant::identified()` says.
    pub fn identified(&self, agent: &str) -> Self {
        Self(posting::identified(&self.0, agent))
    }

    /// The request that revokes it at the revocation endpoint `endpoint` as
    /// `client`, whose answer `read()` reads: a sealed `POST` of a form
    /// that asks for JSON, as `Grant::request()` writes one.
    ///
    /// # Errors
    ///
    /// As `Grant::request()`, and an `OAuthError` of `bad_setting` where
    /// the token is empty.
    pub fn request(&self, endpoint: &str, client: &Client) -> Result<Request, PhpException> {
        posting::request(&self.0, endpoint, client)
    }

    /// The request `request()` writes, with the token and the client's
    /// secret or assertion left empty, as a `Preview`.
    ///
    /// # Errors
    ///
    /// As `request()`, but for an empty credential.
    pub fn preview(&self, endpoint: &str, client: &Client) -> Result<Preview, PhpException> {
        posting::preview(&self.0, endpoint, client)
    }

    /// That `response` says the token is revoked: any success does, as the
    /// service answers `200` both for a token it revoked and for one it did
    /// not know (RFC 7009, section 2.2), and what the body says is not read.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `busy` for `429` and `503`, after which the token
    /// is still to be taken as valid and its revocation asked again; and of
    /// `refused` for any other status that is no success, named by its
    /// code, such as `unsupported_token_type`. An `Error` where the
    /// response was not made by the extension.
    pub fn read(response: &Response) -> Result<(), PhpException> {
        let response = held(response.0.as_ref())?.clone();
        lunarlight_oauth::Revocation::read(response).map_err(OAuthError::thrown)
    }
}
