//! `Lunarlight\OAuth\WellKnown`, where an issuer publishes its metadata,
//! and `Metadata`, what it publishes (`OpenID` Connect Discovery 1.0; RFC
//! 8414), over the crate's.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::class::RegisteredClass as _;
use ext_php_rs::flags::{ClassFlags, DataType};
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;
use lunarlight_oauth::Error;

use super::OAuthError;
use crate::cases;
use crate::http::{Request, Response, held};
use crate::steps::Steps;
use crate::thrown::never_made;

/// Where the metadata of an issuer is published, by the name it has in
/// the URL, as every language names it.
#[php_enum]
#[php(name = "Lunarlight\\OAuth\\WellKnown")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WellKnown {
    /// `OpenID` Connect Discovery 1.0, section 4:
    /// `/.well-known/openid-configuration` after the issuer, its path
    /// included.
    #[default]
    #[php(value = "openid-configuration")]
    OpenIdConfiguration,
    /// RFC 8414, section 3.1: `/.well-known/oauth-authorization-server`
    /// between the issuer's host and its path.
    #[php(value = "oauth-authorization-server")]
    OAuthAuthorizationServer,
}

impl WellKnown {
    /// The crate's case this one is.
    pub(super) const fn read(self) -> lunarlight_oauth::WellKnown {
        match self {
            Self::OpenIdConfiguration => lunarlight_oauth::WellKnown::OpenIdConfiguration,
            Self::OAuthAuthorizationServer => lunarlight_oauth::WellKnown::OAuthAuthorizationServer,
        }
    }
}

/// Registers `WellKnown`, with the methods of its cases, each of which
/// `#[php_impl]` cannot write (see `cases`).
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(super) fn startup() -> ext_php_rs::error::Result<()> {
    let method = |name, handler, answers| {
        FunctionBuilder::new(name, handler)
            .arg(Arg::new("issuer", DataType::String))
            .returns(answers, false, false)
    };
    let request = || DataType::object(Request::CLASS_NAME);
    cases::register::<WellKnown>(vec![
        method("url", url, DataType::String),
        method("urlAllowingHttp", url_allowing_http, DataType::String),
        method("request", request_of, request()),
        method("requestAllowingHttp", request_allowing_http, request()),
    ])
}

/// What `ask` answers for the issuer a method of `WellKnown` was handed, on
/// the case it was called on, its refusal thrown as an `OAuthError`.
fn asked<T: ext_php_rs::convert::IntoZval>(
    call: &mut ExecuteData,
    answered: &mut Zval,
    ask: fn(lunarlight_oauth::WellKnown, &str) -> Result<T, Error>,
) {
    crate::fault::caught(|| {
        let case = cases::this::<WellKnown>(call);
        let mut issuer = Arg::new("issuer", DataType::String);
        if call.parser().arg(&mut issuer).parse().is_err() {
            return;
        }
        let said = case.and_then(|case| {
            let issuer = cases::given::<String>(&mut issuer, "issuer")?;
            ask(case.read(), &issuer).map_err(OAuthError::thrown)
        });
        cases::answer(answered, said);
    });
}

/// `WellKnown::url()`: the URL of the metadata of `issuer`, which loses
/// every `/` at its end first, as both specifications ask.
extern "C" fn url(call: &mut ExecuteData, answered: &mut Zval) {
    asked(call, answered, lunarlight_oauth::WellKnown::url);
}

/// `WellKnown::urlAllowingHttp()`: the same, for an issuer that may be
/// plain `http` to any host.
extern "C" fn url_allowing_http(call: &mut ExecuteData, answered: &mut Zval) {
    asked(
        call,
        answered,
        lunarlight_oauth::WellKnown::url_allowing_http,
    );
}

/// `WellKnown::request()`: a `GET` of its `url()` that asks for JSON and
/// reads at most `Grant::MOST_ANSWER_BYTES` of the answer.
extern "C" fn request_of(call: &mut ExecuteData, answered: &mut Zval) {
    asked(call, answered, |known, issuer| {
        known.request(issuer).map(|request| Request(Some(request)))
    });
}

/// `WellKnown::requestAllowingHttp()`: the same, of its
/// `urlAllowingHttp()`.
extern "C" fn request_allowing_http(call: &mut ExecuteData, answered: &mut Zval) {
    asked(call, answered, |known, issuer| {
        let request = known.request_allowing_http(issuer);
        request.map(|request| Request(Some(request)))
    });
}

/// What an issuer publishes of itself: its endpoints, each one a
/// credential may be sent to, and what it supports. It is the service's
/// own, published before anybody signs in, so it is shown whole.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Metadata")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Metadata(pub(super) lunarlight_oauth::Metadata);

#[php_impl]
impl Metadata {
    /// Refuses to make one: only its readers do (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The metadata `response` gives for `issuer`, which must name it as it
    /// was written, code point for code point, with every endpoint it
    /// names read.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `busy`, `refused` and `too_large` as
    /// `Token::read()` throws them; of `malformed` where it is not one JSON
    /// object, each member once, whose endpoints are strings and whose
    /// lists are lists of strings; of `wrong_issuer` where it names no
    /// issuer or another; and of `bad_url` where an endpoint read is not
    /// one a credential may be sent to, either naming the endpoint. An
    /// `Error` where the response was not made by the extension.
    pub fn read(response: &Response, issuer: &str) -> Result<Self, PhpException> {
        let read = lunarlight_oauth::Metadata::read(held(response.0.as_ref())?, issuer);
        read.map(Self).map_err(OAuthError::thrown)
    }

    /// The same, with only the members `endpoints` names read as
    /// endpoints: `['jwks_uri']` for a caller that wants the service's
    /// keys, and leaves the rest unread rather than be refused for them.
    ///
    /// # Errors
    ///
    /// As `read()`, of the endpoints named alone.
    pub fn read_endpoints(
        response: &Response,
        issuer: &str,
        endpoints: Steps<'_>,
    ) -> Result<Self, PhpException> {
        let response = held(response.0.as_ref())?;
        let endpoints = endpoints.all();
        let read = lunarlight_oauth::Metadata::read_endpoints(response, issuer, &endpoints);
        read.map(Self).map_err(OAuthError::thrown)
    }

    /// The same as `read()`, taking endpoints that are plain `http` to any
    /// host, and not to this machine's alone, for a service on a network
    /// the caller trusts that serves no TLS. The URLs it gives are then
    /// handed to `Grant::allowingHttp()` and `Authorization::allowingHttp()`.
    ///
    /// # Errors
    ///
    /// As `read()`, but for plain `http`.
    pub fn read_allowing_http(response: &Response, issuer: &str) -> Result<Self, PhpException> {
        let response = held(response.0.as_ref())?;
        let read = lunarlight_oauth::Metadata::read_allowing_http(response, issuer);
        read.map(Self).map_err(OAuthError::thrown)
    }

    /// The same as `readEndpoints()`, taking endpoints that are plain
    /// `http` to any host.
    ///
    /// # Errors
    ///
    /// As `readEndpoints()`, but for plain `http`.
    pub fn read_endpoints_allowing_http(
        response: &Response,
        issuer: &str,
        endpoints: Steps<'_>,
    ) -> Result<Self, PhpException> {
        let response = held(response.0.as_ref())?;
        let endpoints = endpoints.all();
        let read =
            lunarlight_oauth::Metadata::read_endpoints_allowing_http(response, issuer, &endpoints);
        read.map(Self).map_err(OAuthError::thrown)
    }

    /// The issuer, as it was asked for and named.
    #[php(getter)]
    pub fn get_issuer(&self) -> String {
        self.0.issuer().to_owned()
    }

    /// The authorization endpoint, where it is named.
    #[php(getter)]
    pub fn get_authorization_endpoint(&self) -> Option<String> {
        self.0.authorization_endpoint().map(str::to_owned)
    }

    /// The token endpoint, where it is named.
    #[php(getter)]
    pub fn get_token_endpoint(&self) -> Option<String> {
        self.0.token_endpoint().map(str::to_owned)
    }

    /// Where its signing keys are published, where it says.
    #[php(getter)]
    pub fn get_jwks_uri(&self) -> Option<String> {
        self.0.jwks_uri().map(str::to_owned)
    }

    /// Whether it takes a PKCE challenge of the method `S256`, as its
    /// `code_challenge_methods_supported` says.
    #[php(getter)]
    pub fn get_pkce(&self) -> bool {
        self.0.pkce()
    }

    /// Whether it names itself in every authorization answer, so that
    /// `Authorization::callback()` is handed the issuer (RFC 9207).
    #[php(getter)]
    pub fn get_iss_parameter(&self) -> bool {
        self.0.iss_parameter()
    }

    /// The endpoint `name`, such as `token_endpoint` or `jwks_uri`, where it
    /// is named and was read.
    pub fn endpoint(&self, name: &str) -> Option<String> {
        self.0.endpoint(name).map(str::to_owned)
    }

    /// The list `name`, such as `scopes_supported`, where it is given.
    pub fn supported(&self, name: &str) -> Option<Vec<String>> {
        self.0.supported(name).map(<[String]>::to_vec)
    }
}
