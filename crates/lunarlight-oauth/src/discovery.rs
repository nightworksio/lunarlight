//! Where a service says where its endpoints are: `OpenID` Connect Discovery
//! 1.0 and OAuth 2.0 Authorization Server Metadata (RFC 8414).

use lunarlight_http::{Method, Plain, Request, Response, media};
use lunarlight_json::{Node, Value};
use lunarlight_secret::SecretText;

use crate::address::{Tail, secure};
use crate::answer::{self, member, text};
use crate::error::{Error, Reason};
use crate::token::MOST_ANSWER_BYTES;

/// The endpoints the metadata may name, each read as a URL a credential
/// may be sent to.
const ENDPOINTS: [&str; 9] = [
    "authorization_endpoint",
    "token_endpoint",
    "userinfo_endpoint",
    "jwks_uri",
    "registration_endpoint",
    "revocation_endpoint",
    "introspection_endpoint",
    "device_authorization_endpoint",
    "end_session_endpoint",
];

/// The lists the metadata may give, each read as a list of strings.
const LISTS: [&str; 9] = [
    "scopes_supported",
    "response_types_supported",
    "grant_types_supported",
    "code_challenge_methods_supported",
    "token_endpoint_auth_methods_supported",
    "token_endpoint_auth_signing_alg_values_supported",
    "id_token_signing_alg_values_supported",
    "subject_types_supported",
    "claims_supported",
];

/// Where the metadata of an issuer is published.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WellKnown {
    /// `OpenID` Connect Discovery 1.0, section 4: `/.well-known/openid-configuration`
    /// after the issuer, its path included.
    OpenIdConfiguration,
    /// RFC 8414, section 3.1: `/.well-known/oauth-authorization-server`
    /// between the issuer's host and its path.
    OAuthAuthorizationServer,
}

impl WellKnown {
    /// The URL of the metadata of `issuer`, which loses every `/` at its
    /// end first.
    ///
    /// Both specifications have "any terminating `/`" removed before the
    /// well-known path is written (`OpenID` Connect Discovery 1.0, section
    /// 4; RFC 8414, section 3.1), so `https://example.com/a//` is asked at
    /// the same URL as `https://example.com/a`. The issuer itself is still
    /// taken as written: the metadata must name it code point for code
    /// point, its `/`s included, to be read.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where `issuer` is not one a credential may be sent
    /// to, or has a query or a fragment, which an issuer never has (RFC
    /// 8414, section 2).
    pub fn url(self, issuer: &str) -> Result<String, Error> {
        self.url_over(issuer, Plain::Loopback)
    }

    /// The same, for an issuer that may be plain `http` to any host, and
    /// not to this machine's alone: the issuer of a service whose
    /// [`Metadata`] is read with [`Metadata::read_allowing_http`].
    ///
    /// Where plain `http` to a host other than this machine is taken, it is
    /// a choice to send the credential where whoever is on the way can read
    /// it: for a service on a network the caller trusts that serves no TLS,
    /// such as one beside it on a private network or one a test starts.
    /// A login, a fragment and any other scheme are refused all the same.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url) says, but for plain `http`.
    pub fn url_allowing_http(self, issuer: &str) -> Result<String, Error> {
        self.url_over(issuer, Plain::Allowed)
    }

    /// The URL of the metadata of `issuer`, which may be plain `http` where
    /// `http` says.
    fn url_over(self, issuer: &str, http: Plain) -> Result<String, Error> {
        let issuer = secure(issuer, Tail::Path, http)?;
        let trimmed = issuer.trim_end_matches('/');
        Ok(match self {
            Self::OpenIdConfiguration => format!("{trimmed}/.well-known/openid-configuration"),
            Self::OAuthAuthorizationServer => {
                let after = trimmed.find("://").map_or(0, |at| at.saturating_add(3));
                let path = trimmed
                    .get(after..)
                    .and_then(|rest| rest.find('/'))
                    .map_or(trimmed.len(), |at| at.saturating_add(after));
                let (origin, path) = trimmed.split_at_checked(path).unwrap_or((trimmed, ""));
                format!("{origin}/.well-known/oauth-authorization-server{path}")
            }
        })
    }

    /// The request for the metadata of `issuer`: a `GET` of
    /// [`url`](Self::url) that asks for JSON and reads at most
    /// [`MOST_ANSWER_BYTES`] of the answer.
    ///
    /// # Errors
    ///
    /// As [`url`](Self::url) says.
    pub fn request(self, issuer: &str) -> Result<Request, Error> {
        Ok(Self::fetching(self.url(issuer)?))
    }

    /// The request for the metadata of `issuer`, which may be plain `http`
    /// to any host: a `GET` of [`url_allowing_http`](Self::url_allowing_http),
    /// as [`request`](Self::request) writes it.
    ///
    /// # Errors
    ///
    /// As [`url_allowing_http`](Self::url_allowing_http) says.
    pub fn request_allowing_http(self, issuer: &str) -> Result<Request, Error> {
        Ok(Self::fetching(self.url_allowing_http(issuer)?))
    }

    /// A `GET` of `url` that asks for JSON and reads at most
    /// [`MOST_ANSWER_BYTES`] of the answer.
    fn fetching(url: String) -> Request {
        Request::new(Method::Get, SecretText::plain(url))
            .accepting(media::JSON)
            .at_most(MOST_ANSWER_BYTES)
    }
}

/// What a service says of itself: its issuer, its endpoints, and what it
/// supports.
///
/// Only an answer that names the issuer that was asked for is read (RFC
/// 8414, section 3.3; `OpenID` Connect Discovery 1.0, section 4.3), and
/// only one whose endpoints that are read are each a URL a credential may
/// be sent to: every endpoint it may name, with [`read`](Self::read), or
/// those the caller names alone, with
/// [`read_endpoints`](Self::read_endpoints). An endpoint the caller does
/// not send to is no danger, however it is written, so a caller that asks
/// one endpoint of a service, its keys most often, reads that one and
/// leaves the rest unread rather than be refused for them. A refusal names
/// the endpoint, [`Error::endpoint`], and what is wrong with its URL,
/// [`Error::fault`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    issuer: String,
    endpoints: Vec<(String, String)>,
    lists: Vec<(&'static str, Vec<String>)>,
    iss_parameter: bool,
}

impl Metadata {
    /// The metadata `response` gives for `issuer`, which must name it as
    /// it was written, code point for code point.
    ///
    /// # Errors
    ///
    /// [`Reason::Busy`], [`Reason::Refused`] and [`Reason::TooLarge`] as
    /// [`Token::read`](crate::Token::read) answers them;
    /// [`Reason::Malformed`] where it is not one JSON object, each member
    /// once, whose endpoints are strings and whose lists are lists of
    /// strings; [`Reason::Issuer`] where it names no issuer or another; and
    /// [`Reason::Url`] where an endpoint is not one a credential may be
    /// sent to. Either of the last two names the endpoint and, for a URL,
    /// its fault.
    pub fn read(response: &Response, issuer: &str) -> Result<Self, Error> {
        Self::read_over(response, issuer, Plain::Loopback, &ENDPOINTS)
    }

    /// The metadata `response` gives for `issuer`, as [`read`](Self::read)
    /// reads it, with only the members `endpoints` names read as
    /// endpoints: `&["jwks_uri"]` for a caller that wants the service's
    /// keys alone. Any member may be named, one this crate does not list
    /// among them, and an endpoint that is not named is not read, so
    /// [`endpoint`](Self::endpoint) answers nothing for it.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) says, of the endpoints named alone.
    pub fn read_endpoints(
        response: &Response,
        issuer: &str,
        endpoints: &[&str],
    ) -> Result<Self, Error> {
        Self::read_over(response, issuer, Plain::Loopback, endpoints)
    }

    /// The same, taking endpoints that are plain `http` to any host, and
    /// not to this machine's alone. The URLs it gives are then handed to
    /// [`Grant::allowing_http`](crate::Grant::allowing_http) and
    /// [`Authorization::allowing_http`](crate::Authorization::allowing_http).
    ///
    /// Where plain `http` to a host other than this machine is taken, it is
    /// a choice to send the credential where whoever is on the way can read
    /// it: for a service on a network the caller trusts that serves no TLS,
    /// such as one beside it on a private network or one a test starts.
    /// A login, a fragment and any other scheme are refused all the same.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) says, but for plain `http`.
    pub fn read_allowing_http(response: &Response, issuer: &str) -> Result<Self, Error> {
        Self::read_over(response, issuer, Plain::Allowed, &ENDPOINTS)
    }

    /// The same as [`read_endpoints`](Self::read_endpoints), taking
    /// endpoints that are plain `http` to any host, as
    /// [`read_allowing_http`](Self::read_allowing_http) takes them.
    ///
    /// # Errors
    ///
    /// As [`read_endpoints`](Self::read_endpoints) says, but for plain
    /// `http`.
    pub fn read_endpoints_allowing_http(
        response: &Response,
        issuer: &str,
        endpoints: &[&str],
    ) -> Result<Self, Error> {
        Self::read_over(response, issuer, Plain::Allowed, endpoints)
    }

    /// The metadata `response` gives for `issuer`, the members `named`
    /// read as its endpoints, plain `http` where `http` says.
    fn read_over(
        response: &Response,
        issuer: &str,
        http: Plain,
        named: &[&str],
    ) -> Result<Self, Error> {
        let document = answer::object(answer::body(response)?)?;
        let root = document.root();
        if text(&root, "issuer")? != Some(issuer) {
            return Err(Error::new(Reason::Issuer));
        }
        let mut endpoints: Vec<(String, String)> = Vec::new();
        for &name in named {
            if endpoints.iter().any(|(read, _)| read == name) {
                continue;
            }
            let at = |error: Error| error.at_endpoint(name);
            if let Some(url) = text(&root, name).map_err(at)? {
                let url = secure(url, Tail::Query, http).map_err(at)?;
                endpoints.push((name.to_owned(), url.to_owned()));
            }
        }
        let mut lists = Vec::new();
        for name in LISTS {
            if let Some(list) = member(&root, name) {
                lists.push((name, strings(&list)?));
            }
        }
        let iss_parameter = match member(&root, "authorization_response_iss_parameter_supported")
            .map(|node| node.value())
        {
            None => false,
            Some(Value::Bool(supported)) => supported,
            Some(_) => return Err(Error::new(Reason::Malformed)),
        };
        Ok(Self {
            issuer: issuer.to_owned(),
            endpoints,
            lists,
            iss_parameter,
        })
    }

    /// The issuer, as it was asked for and named.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// The endpoint `name`, such as `token_endpoint` or `jwks_uri`, where
    /// it is named and was read. [`read`](Self::read) reads the
    /// authorization, token, userinfo, registration, revocation,
    /// introspection, device authorization and end session endpoints, and
    /// `jwks_uri`; [`read_endpoints`](Self::read_endpoints) those its
    /// caller names.
    #[must_use]
    pub fn endpoint(&self, name: &str) -> Option<&str> {
        self.endpoints
            .iter()
            .find(|(named, _)| *named == name)
            .map(|(_, url)| url.as_str())
    }

    /// The authorization endpoint, where it is named.
    #[must_use]
    pub fn authorization_endpoint(&self) -> Option<&str> {
        self.endpoint("authorization_endpoint")
    }

    /// The token endpoint, where it is named.
    #[must_use]
    pub fn token_endpoint(&self) -> Option<&str> {
        self.endpoint("token_endpoint")
    }

    /// Where its signing keys are published, where it says.
    #[must_use]
    pub fn jwks_uri(&self) -> Option<&str> {
        self.endpoint("jwks_uri")
    }

    /// The list `name`, such as `scopes_supported`, where it is given.
    /// Those read are the scopes, response types, grant types, code
    /// challenge methods, token endpoint authentication methods and their
    /// signing algorithms, ID token signing algorithms, subject types and
    /// claims supported.
    #[must_use]
    pub fn supported(&self, name: &str) -> Option<&[String]> {
        self.lists
            .iter()
            .find(|(named, _)| *named == name)
            .map(|(_, list)| list.as_slice())
    }

    /// Whether it takes a PKCE challenge of the method `S256`, as its
    /// `code_challenge_methods_supported` says. A service that does not
    /// list it may still take it, but has not said so (RFC 8414, section
    /// 2).
    #[must_use]
    pub fn pkce(&self) -> bool {
        self.supported("code_challenge_methods_supported")
            .is_some_and(|methods| methods.iter().any(|method| method == "S256"))
    }

    /// Whether it names itself in every authorization answer, as `iss`, so
    /// that [`callback`](crate::callback) is to be handed the issuer (RFC
    /// 9207, section 3).
    #[must_use]
    pub const fn iss_parameter(&self) -> bool {
        self.iss_parameter
    }
}

/// The strings of the list `node`.
fn strings(node: &Node<'_>) -> Result<Vec<String>, Error> {
    let malformed = || Error::new(Reason::Malformed);
    let Value::Array(list) = node.value() else {
        return Err(malformed());
    };
    list.items()
        .map(|item| item.as_str().map(str::to_owned).ok_or_else(malformed))
        .collect()
}

#[cfg(test)]
mod tests;
