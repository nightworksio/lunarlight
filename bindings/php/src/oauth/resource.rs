//! `Lunarlight\OAuth\ProtectedResource`, what an API says of itself (RFC
//! 9728), and `BearerChallenge` with its `BearerFault`, the
//! `WWW-Authenticate` a request without a good token is answered with (RFC
//! 6750), over the crate's.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{OAuthError, Refused};
use crate::http::{Request, Response, held};

/// What a challenge names as wrong with a request (RFC 6750, section 3.1),
/// by its error code.
#[php_enum]
#[php(name = "Lunarlight\\OAuth\\BearerFault")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BearerFault {
    /// The request is not one: it carries two tokens, or one it cannot be
    /// read from. It is answered with `400`.
    #[default]
    #[php(value = "invalid_request")]
    InvalidRequest,
    /// The token expired, was revoked, is malformed or is no good for
    /// another reason. It is answered with `401`.
    #[php(value = "invalid_token")]
    InvalidToken,
    /// The token is good and lacks a scope. It is answered with `403`.
    #[php(value = "insufficient_scope")]
    InsufficientScope,
}

impl BearerFault {
    /// The crate's fault this case is.
    const fn read(self) -> lunarlight_oauth::BearerFault {
        match self {
            Self::InvalidRequest => lunarlight_oauth::BearerFault::InvalidRequest,
            Self::InvalidToken => lunarlight_oauth::BearerFault::InvalidToken,
            Self::InsufficientScope => lunarlight_oauth::BearerFault::InsufficientScope,
        }
    }

    /// The case of the crate's `fault`, read by its code, or none for a
    /// fault PHP has no case for yet, which no build of the extension's own
    /// crate names.
    pub(super) fn of(fault: lunarlight_oauth::BearerFault) -> Option<Self> {
        Self::try_from(fault.name()).ok()
    }
}

/// An API that is reached with access tokens, as its metadata says it (RFC
/// 9728): its own identifier, the authorization servers whose tokens it
/// takes, and the scopes it knows. It serves `document()` at
/// `$metadataUrl`, as `application/json`, and names that URL in its
/// `BearerChallenge`. It holds no credential.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\ProtectedResource")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct ProtectedResource(pub(super) lunarlight_oauth::ProtectedResource);

#[php_impl]
impl ProtectedResource {
    /// The API whose identifier is `resource`: the URL its clients know it
    /// by, and the audience of its tokens.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_url` where it is not `https`, or `http` on
    /// this machine, or has a login or a fragment, which an identifier
    /// never has (RFC 9728, section 1.2).
    pub fn __construct(resource: &str) -> Result<Self, PhpException> {
        let made = lunarlight_oauth::ProtectedResource::new(resource);
        made.map(Self).map_err(OAuthError::thrown)
    }

    /// The same, for an API and authorization servers that may be plain
    /// `http` to any host, as `Metadata::readAllowingHttp()` says: for a
    /// network the caller trusts that serves no TLS.
    ///
    /// # Errors
    ///
    /// As the constructor's, but for plain `http`.
    pub fn new_allowing_http(resource: &str) -> Result<Self, PhpException> {
        let made = lunarlight_oauth::ProtectedResource::new_allowing_http(resource);
        made.map(Self).map_err(OAuthError::thrown)
    }

    /// The same API, taking the tokens of one more authorization server, by
    /// its issuer.
    pub fn authorization_server(&self, issuer: &str) -> Self {
        Self(self.0.clone().authorization_server(issuer))
    }

    /// The same API, knowing one more scope a client may ask for.
    pub fn scope(&self, scope: &str) -> Self {
        Self(self.0.clone().scope(scope))
    }

    /// The same API, taking a token one more way: `header`, in the
    /// `Authorization`, or `body` or `query`, which RFC 6750 (sections 2.2
    /// and 2.3) advises against.
    pub fn bearer_method(&self, method: &str) -> Self {
        Self(self.0.clone().bearer_method(method))
    }

    /// The same API, named `name` to a person.
    pub fn named(&self, name: &str) -> Self {
        Self(self.0.clone().named(name))
    }

    /// Its metadata, as compact JSON: `resource`, `authorization_servers`,
    /// `scopes_supported`, `bearer_methods_supported` and `resource_name`,
    /// each it has, in that order.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_url` where an authorization server is not an
    /// issuer a credential may be sent to, naming the member; and of
    /// `bad_setting` where a scope is none RFC 6749 (section 3.3) writes,
    /// or a method is not one of the three RFC 6750 defines.
    pub fn document(&self) -> Result<String, PhpException> {
        self.0.document().map_err(OAuthError::thrown)
    }

    /// Where its metadata is: `/.well-known/oauth-protected-resource`
    /// between its host and its path or query, a `/` that ends the host
    /// alone taken out (RFC 9728, section 3.1).
    #[php(getter)]
    pub fn get_metadata_url(&self) -> String {
        self.0.metadata_url()
    }

    /// Its identifier.
    #[php(getter)]
    pub fn get_resource(&self) -> String {
        self.0.resource().to_owned()
    }

    /// The issuers of the authorization servers whose tokens it takes.
    #[php(getter)]
    pub fn get_authorization_servers(&self) -> Vec<String> {
        self.0.authorization_servers().to_vec()
    }

    /// The scopes it says it knows.
    #[php(getter)]
    pub fn get_scopes(&self) -> Vec<String> {
        self.0.scopes().to_vec()
    }

    /// How it takes a token, `header`, `body` or `query`, where it says: an
    /// empty list is an API that takes no bearer token (RFC 9728, section
    /// 2).
    #[php(getter)]
    pub fn get_bearer_methods(&self) -> Option<Vec<String>> {
        self.0.bearer_methods().map(<[String]>::to_vec)
    }

    /// Its name to a person, where it says one.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        self.0.name().map(str::to_owned)
    }

    /// The request for the metadata of `resource`: a `GET` of its
    /// `$metadataUrl` that asks for JSON and reads at most
    /// `Grant::MOST_ANSWER_BYTES` of the answer.
    ///
    /// # Errors
    ///
    /// As the constructor's.
    pub fn request(resource: &str) -> Result<Request, PhpException> {
        let written = lunarlight_oauth::ProtectedResource::request(resource);
        written
            .map(|request| Request(Some(request)))
            .map_err(OAuthError::thrown)
    }

    /// The same, for a `resource` that may be plain `http` to any host.
    ///
    /// # Errors
    ///
    /// As `newAllowingHttp()`'s.
    pub fn request_allowing_http(resource: &str) -> Result<Request, PhpException> {
        let written = lunarlight_oauth::ProtectedResource::request_allowing_http(resource);
        written
            .map(|request| Request(Some(request)))
            .map_err(OAuthError::thrown)
    }

    /// The metadata `response` gives for `resource`, which must name it as
    /// it was written, code point for code point (RFC 9728, section 3.3):
    /// the identifier the metadata was asked for by, or the URL the API was
    /// asked at where its challenge said where the metadata is.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `busy`, `refused` and `too_large` as
    /// `Token::read()` throws them; of `malformed` where it is not one JSON
    /// object, each member once, of the types RFC 9728 gives them; of
    /// `wrong_resource` where it names no API or another; and of `bad_url`
    /// where an authorization server is not an issuer a credential may be
    /// sent to, naming the member. An `Error` where the response was not
    /// made by the extension, which PHP never makes of a final class of it.
    pub fn read(response: &Response, resource: &str) -> Result<Self, PhpException> {
        let read = lunarlight_oauth::ProtectedResource::read(held(response.0.as_ref())?, resource);
        read.map(Self).map_err(OAuthError::thrown)
    }

    /// The same, taking an API and authorization servers that are plain
    /// `http` to any host.
    ///
    /// # Errors
    ///
    /// As `read()`'s, but for plain `http`.
    pub fn read_allowing_http(response: &Response, resource: &str) -> Result<Self, PhpException> {
        let response = held(response.0.as_ref())?;
        let read = lunarlight_oauth::ProtectedResource::read_allowing_http(response, resource);
        read.map(Self).map_err(OAuthError::thrown)
    }
}

/// The `Bearer` challenge an API writes into `WWW-Authenticate` (RFC 6750,
/// section 3): what is wrong, the scope the request needs, and where the
/// API says which servers issue its tokens (RFC 9728, section 5.1). A
/// request that carries no token at all is challenged with no fault, as
/// section 3.1 asks.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\BearerChallenge")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct BearerChallenge(lunarlight_oauth::BearerChallenge);

#[php_impl]
impl BearerChallenge {
    /// The challenge that says no more than that a bearer token is needed.
    pub fn __construct() -> Self {
        Self(lunarlight_oauth::BearerChallenge::new())
    }

    /// The same challenge, naming the `realm` that is protected.
    pub fn realm(&self, realm: &str) -> Self {
        Self(self.0.clone().realm(realm))
    }

    /// The same challenge, naming what is wrong with the request.
    pub fn fault(&self, fault: BearerFault) -> Self {
        Self(self.0.clone().fault(fault.read()))
    }

    /// The same challenge, for a token that was refused: with the fault of
    /// `Refused::$fault`, and with none for one that was not checked, which
    /// no challenge answers.
    ///
    /// # Errors
    ///
    /// An `Error` where the refusal was not made by the extension, which
    /// PHP never makes of a final class of it.
    pub fn refused(&self, refused: &Refused) -> Result<Self, PhpException> {
        Ok(Self(self.0.clone().refused(refused.held()?)))
    }

    /// The same challenge, naming one more scope the request needs.
    pub fn scope(&self, scope: &str) -> Self {
        Self(self.0.clone().scope(scope))
    }

    /// The same challenge, naming where the metadata of `resource` is.
    pub fn resource(&self, resource: &ProtectedResource) -> Self {
        Self(self.0.clone().resource(&resource.0))
    }

    /// The status its answer has: its fault's, and `401` with none.
    #[php(getter)]
    pub fn get_status(&self) -> i64 {
        i64::from(self.0.status())
    }

    /// The value of the `WWW-Authenticate` field: `realm`, `error`,
    /// `scope` and `resource_metadata`, those it has, in that order.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_setting` where the realm holds a character
    /// that is not printable ASCII, or a scope is empty or holds one that
    /// RFC 6749 (section 3.3) leaves out of a scope: a space, a quote or a
    /// backslash.
    pub fn header(&self) -> Result<String, PhpException> {
        self.0.header().map_err(OAuthError::thrown)
    }
}
