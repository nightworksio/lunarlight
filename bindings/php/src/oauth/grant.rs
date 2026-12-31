//! `Lunarlight\OAuth\Grant`, the grant a token is asked for with, its
//! `Exchange`, the `Encoding` a form is written in, `TokenType`'s names of
//! the tokens an exchange presents, and `Preview`, the request written with
//! every credential left empty, over the crate's.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::posting;
use super::{Client, Verifier};
use crate::http::{Method, Request, listed};
use crate::secret::Secret;
use crate::steps::Steps;
use crate::thrown::{made_by_factories, never_made};

/// How a form's names and values are written, by the name each has in
/// every language. A server decodes either alike; which one a request is
/// written in matters to a caller that holds the bytes it sends to a
/// record, or signs them.
#[php_enum]
#[php(name = "Lunarlight\\OAuth\\Encoding")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encoding {
    /// As the URL Standard writes a form: ASCII letters, digits and `*-._`
    /// kept, a space as `+`, and every other byte as `%XX`, `~` among them.
    #[default]
    #[php(value = "form")]
    Form,
    /// As RFC 3986 writes a part of a URL (section 2.3): ASCII letters,
    /// digits and `-._~` kept, and every other byte as `%XX`, a space as
    /// `%20` and `*` among them.
    #[php(value = "unreserved")]
    Unreserved,
}

impl Encoding {
    /// The crate's encoding this case is.
    pub(super) const fn read(self) -> lunarlight_oauth::Encoding {
        match self {
            Self::Form => lunarlight_oauth::Encoding::Form,
            Self::Unreserved => lunarlight_oauth::Encoding::Unreserved,
        }
    }
}

/// The types of token a token exchange names (RFC 8693, section 3). Only
/// its constants are read.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\TokenType")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct TokenType;

#[php_impl]
impl TokenType {
    /// An OAuth 2.0 access token.
    const ACCESS_TOKEN: &'static str = lunarlight_oauth::token_type::ACCESS_TOKEN;

    /// An OAuth 2.0 refresh token.
    const REFRESH_TOKEN: &'static str = lunarlight_oauth::token_type::REFRESH_TOKEN;

    /// An `OpenID` Connect ID token.
    const ID_TOKEN: &'static str = lunarlight_oauth::token_type::ID_TOKEN;

    /// A SAML 1.1 assertion, in base64url. Named as it is, since
    /// ext-php-rs would part the `L` from the `1`.
    #[php(name = "SAML1")]
    const SAML1: &'static str = lunarlight_oauth::token_type::SAML1;

    /// A SAML 2.0 assertion, in base64url. Named as it is, since
    /// ext-php-rs would part the `L` from the `2`.
    #[php(name = "SAML2")]
    const SAML2: &'static str = lunarlight_oauth::token_type::SAML2;

    /// A JWT, such as the token a CI job is given for a federated
    /// credential.
    const JWT: &'static str = lunarlight_oauth::token_type::JWT;
}

/// What a token exchange presents and asks for (RFC 8693, section 2.1): a
/// CI job's own token, exchanged at a security token service for an
/// access token a workload identity provider trusts it for, is one. Each
/// token it presents is a `Secret`.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Exchange")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Exchange(lunarlight_oauth::Exchange);

#[php_impl]
impl Exchange {
    /// An exchange of `subject`, a token of the type `subjectType`, one of
    /// `TokenType`'s.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the token is not UTF-8.
    #[php(sensitive(subject))]
    pub fn __construct(subject: &Secret, subject_type: &str) -> Result<Self, PhpException> {
        let made = lunarlight_oauth::Exchange::new(subject.text()?, subject_type);
        Ok(Self(made))
    }

    /// The same exchange, presenting `actor`, of the type `actorType`, as
    /// the party that acts for the subject.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the token is not UTF-8.
    #[php(sensitive(actor))]
    pub fn actor(&self, actor: &Secret, actor_type: &str) -> Result<Self, PhpException> {
        Ok(Self(self.0.clone().actor(actor.text()?, actor_type)))
    }
}

/// A grant presented at a token endpoint, with the parameters it adds.
/// Its body is written in the order RFC 6749 and its extensions list the
/// parameters in, the grant's first and the client's last, in
/// `Encoding::Form`, unless `order()` and `encoding()` name another. Every
/// credential it carries is a `Secret`, so a dump shows none of them.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Grant")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Grant(pub(super) lunarlight_oauth::Grant);

#[php_impl]
impl Grant {
    /// The grant a JWT is presented as (RFC 7523, section 2.1).
    const JWT_BEARER: &'static str = lunarlight_oauth::JWT_BEARER;

    /// The grant a device is given a token by once its user approved it
    /// (RFC 8628, section 3.4).
    const DEVICE_CODE: &'static str = lunarlight_oauth::DEVICE_CODE;

    /// The grant one token is exchanged for another by (RFC 8693, section
    /// 2.1).
    const TOKEN_EXCHANGE: &'static str = lunarlight_oauth::TOKEN_EXCHANGE;

    /// The most bytes of a token endpoint's or a provider's answer that are
    /// read.
    const MOST_ANSWER_BYTES: usize = lunarlight_oauth::MOST_ANSWER_BYTES;

    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The client credentials grant: a token for the client itself (RFC
    /// 6749, section 4.4).
    pub fn client_credentials() -> Self {
        Self(lunarlight_oauth::Grant::client_credentials())
    }

    /// A refresh token, for a new access token (RFC 6749, section 6).
    ///
    /// # Errors
    ///
    /// A `ValueError` where the token is not UTF-8.
    #[php(sensitive(token))]
    pub fn refresh(token: &Secret) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_oauth::Grant::refresh(token.text()?)))
    }

    /// A JWT presented as the grant itself (RFC 7523, section 2.1), such as
    /// a service account's signed `Assertion`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the assertion is not UTF-8.
    #[php(sensitive(assertion))]
    pub fn jwt_bearer(assertion: &Secret) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_oauth::Grant::jwt_bearer(assertion.text()?)))
    }

    /// The code a browser came back with (RFC 6749, section 4.1.3), with
    /// the `redirect_uri` the authorization request sent, where it sent one,
    /// and the verifier whose challenge it sent (RFC 7636, section 4.5).
    ///
    /// # Errors
    ///
    /// A `ValueError` where the code is not UTF-8.
    #[php(sensitive(code))]
    pub fn authorization_code(
        code: &Secret,
        redirect_uri: Option<&str>,
        verifier: Option<&Verifier>,
    ) -> Result<Self, PhpException> {
        let made = lunarlight_oauth::Grant::authorization_code(
            code.text()?,
            redirect_uri,
            verifier.map(|verifier| &verifier.0),
        );
        Ok(Self(made))
    }

    /// The device code a device authorization answered with, presented
    /// once its user approved it (RFC 8628, section 3.4), as
    /// `Device::grant()` presents it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the code is not UTF-8.
    #[php(sensitive(code))]
    pub fn device_code(code: &Secret) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_oauth::Grant::device_code(code.text()?)))
    }

    /// A token exchange (RFC 8693, section 2.1).
    pub fn token_exchange(exchange: &Exchange) -> Self {
        Self(lunarlight_oauth::Grant::token_exchange(exchange.0.clone()))
    }

    /// A grant of a type no factory here names, such as a SAML 2.0
    /// bearer's, with its own parameters added by `with()`.
    pub fn extension(grant_type: &str) -> Self {
        Self(lunarlight_oauth::Grant::extension(grant_type))
    }

    /// The same grant, asking for a token for the resource `uri`; a token
    /// exchange may name several (RFC 8693, section 2.1; RFC 8707).
    pub fn resource(&self, uri: &str) -> Self {
        Self(self.0.clone().resource(uri))
    }

    /// The same grant, asking for a token for `audience`; a token exchange
    /// may name several (RFC 8693, section 2.1).
    pub fn audience(&self, audience: &str) -> Self {
        Self(self.0.clone().audience(audience))
    }

    /// The same grant, asking for `scope`: the scopes, joined by spaces.
    pub fn scope(&self, scope: &str) -> Self {
        Self(self.0.clone().scope(scope))
    }

    /// The same grant, asking for a token of `tokenType`, one of
    /// `TokenType`'s (RFC 8693, section 2.1).
    pub fn requested_token_type(&self, token_type: &str) -> Self {
        Self(self.0.clone().requested_token_type(token_type))
    }

    /// The same grant, with the parameter `name` set to `value`: one a
    /// service asks for that OAuth does not define.
    pub fn with(&self, name: &str, value: &str) -> Self {
        Self(self.0.clone().with(name, value))
    }

    /// The same grant, with the parameter `name` set to the credential
    /// `value`, which is shown nowhere.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the credential is not UTF-8.
    #[php(sensitive(value))]
    pub fn with_secret(&self, name: &str, value: &Secret) -> Result<Self, PhpException> {
        Ok(Self(self.0.clone().with_secret(name, value.text()?)))
    }

    /// The same grant, written for a token endpoint that may be plain
    /// `http` to any host, and not to this machine's alone: a choice to
    /// send the credential where whoever is on the way can read it, for a
    /// service on a network the caller trusts that serves no TLS. A login,
    /// a fragment and any other scheme are refused all the same.
    pub fn allowing_http(&self) -> Self {
        Self(posting::allowed(&self.0))
    }

    /// The same grant, writing its body's parameters in `names`' order:
    /// those it names first, each where it is named, and the rest after
    /// them in the order they are written without it. A name the body does
    /// not send is passed over; `request()` refuses an order that names a
    /// parameter twice.
    pub fn order(&self, names: Steps<'_>) -> Self {
        Self(posting::ordered(&self.0, names))
    }

    /// The same grant, writing its body, and the client's id and secret
    /// where it sends them in HTTP Basic, in `encoding`.
    pub fn encoding(&self, encoding: Encoding) -> Self {
        Self(posting::encoded(&self.0, encoding))
    }

    /// The same grant, reading no more than `bytes` of the answer, nor more
    /// than `MOST_ANSWER_BYTES`, which `Token::read()` reads at most.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below zero.
    pub fn within(&self, bytes: i64) -> Result<Self, PhpException> {
        posting::within(&self.0, bytes).map(Self)
    }

    /// The same grant, saying who sends it by its `User-Agent`, `agent`.
    /// `request()` refuses one that is empty, holds a control character but
    /// a tab or a character past ASCII, or has white space at an end.
    pub fn identified(&self, agent: &str) -> Self {
        Self(posting::identified(&self.0, agent))
    }

    /// The request that presents it at the token endpoint `endpoint` as
    /// `client`: a `POST` of a form, which carries credentials and so is
    /// sealed, asking for JSON and reading at most `MOST_ANSWER_BYTES` of
    /// the answer, or less where `within()` says. Its headers are the
    /// `User-Agent` where `identified()` names one, the `Content-Type`, the
    /// `Accept` and the client's `Authorization` where it sends one, in
    /// that order. The caller's own client sends it.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_url` where `endpoint` is not one a
    /// credential may be sent to, plain `http` elsewhere than this machine
    /// among them unless `allowingHttp()` allows it, and of `bad_setting`
    /// where a value is empty, a parameter is named twice, its own and the
    /// client's together, the order names one twice, or the agent cannot
    /// be sent.
    pub fn request(&self, endpoint: &str, client: &Client) -> Result<Request, PhpException> {
        posting::request(&self.0, endpoint, client)
    }

    /// The request `request()` writes, with every credential it carries
    /// left empty, as a `Preview`, which no client sends: for a caller that
    /// shows what it would send, as a dry run does.
    ///
    /// # Errors
    ///
    /// As `request()`, but for an empty credential.
    pub fn preview(&self, endpoint: &str, client: &Client) -> Result<Preview, PhpException> {
        posting::preview(&self.0, endpoint, client)
    }
}

/// A request as `Grant::request()`, `DeviceAuthorization::request()` or
/// `Revocation::request()` writes it, with every credential it carries left
/// empty: a refresh token, an assertion, a code and its verifier, a device
/// code, a token exchanged or revoked, a client's secret or assertion in
/// the body, and its secret in HTTP Basic, which carries the client's id
/// and an empty password. It is no `Request`, so no client sends it, and it
/// holds no credential, so it is shown as it is.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Preview")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Preview(pub(super) lunarlight_oauth::Preview);

#[php_impl]
impl Preview {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// Its method: `POST`, as every request's here.
    #[php(getter)]
    pub fn get_method(&self) -> Method {
        Method::of_read(self.0.method())
    }

    /// The endpoint it is for, as the caller wrote it, its query with it.
    #[php(getter)]
    pub fn get_url(&self) -> String {
        self.0.url().to_owned()
    }

    /// Its headers, each a list of its name and its value, in the order the
    /// request writes them.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    #[php(getter)]
    pub fn get_headers(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let headers = self.0.headers().iter();
        listed(headers.map(|(name, value)| (name.clone(), value.clone())))
    }

    /// Its body, the form.
    #[php(getter)]
    pub fn get_body(&self) -> String {
        self.0.body().to_owned()
    }
}
