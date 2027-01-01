//! What an API says of itself, so that a client learns which servers issue
//! its tokens: OAuth 2.0 Protected Resource Metadata (RFC 9728).

use lunarlight_http::authorization::is_scope;
use lunarlight_http::{Plain, Request, Response};
use lunarlight_json::New;

use crate::address::{Tail, parted, secure};
use crate::answer::{self, member, strings, text};
use crate::discovery::WellKnown;
use crate::error::{Error, Reason};

/// The member that lists the issuers of the API's tokens.
const SERVERS: &str = "authorization_servers";

/// The member that lists the scopes a client asks for.
const SCOPES: &str = "scopes_supported";

/// The member that lists how a token may be sent.
const METHODS: &str = "bearer_methods_supported";

/// An API that is reached with access tokens, as its metadata says it (RFC
/// 9728): its own identifier, the authorization servers whose tokens it
/// takes, and the scopes it knows.
///
/// The API serves [`document`](Self::document) at
/// [`metadata_url`](Self::metadata_url), as `application/json`, and names
/// that URL in its [`BearerChallenge`](crate::BearerChallenge). A client
/// that was told nothing but the API's URL so learns where to ask for a
/// token.
///
/// ```
/// use lunarlight_http::{Headers, Response};
/// use lunarlight_oauth::ProtectedResource;
///
/// let api = ProtectedResource::new("https://api.example/notes")?
///     .authorization_server("https://id.example")
///     .scope("notes:read")
///     .bearer_method("header");
/// assert_eq!(
///     api.document()?,
///     concat!(
///         r#"{"resource":"https://api.example/notes","#,
///         r#""authorization_servers":["https://id.example"],"#,
///         r#""scopes_supported":["notes:read"],"#,
///         r#""bearer_methods_supported":["header"]}"#,
///     )
/// );
///
/// // A client asks for it, and reads it for the API it asked alone.
/// let request = ProtectedResource::request("https://api.example/notes")?;
/// assert_eq!(request.url.expose().as_str(), api.metadata_url());
/// let answer = Response::new(200, Headers::new(), api.document()?);
/// let read = ProtectedResource::read(&answer, "https://api.example/notes")?;
/// assert_eq!(read.authorization_servers(), ["https://id.example"]);
/// assert!(ProtectedResource::read(&answer, "https://api.example/other").is_err());
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct ProtectedResource {
    resource: String,
    http: Plain,
    servers: Vec<String>,
    scopes: Vec<String>,
    methods: Option<Vec<String>>,
    name: Option<String>,
}

impl ProtectedResource {
    /// The API whose identifier is `resource`: the URL its clients know it
    /// by, and the audience of its tokens.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where it is not `https`, or `http` on this machine,
    /// or has a login or a fragment, which an identifier never has (RFC
    /// 9728, section 1.2).
    pub fn new(resource: &str) -> Result<Self, Error> {
        Self::over(resource, Plain::Loopback)
    }

    /// The same, for an API and authorization servers that may be plain
    /// `http` to any host, as
    /// [`Metadata::read_allowing_http`](crate::Metadata::read_allowing_http)
    /// says: for a network the caller trusts that serves no TLS.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new) says, but for plain `http`.
    pub fn new_allowing_http(resource: &str) -> Result<Self, Error> {
        Self::over(resource, Plain::Allowed)
    }

    /// The API `resource`, saying nothing more of itself.
    fn over(resource: &str, http: Plain) -> Result<Self, Error> {
        Ok(Self {
            resource: secure(resource, Tail::Query, http)?.to_owned(),
            http,
            servers: Vec::new(),
            scopes: Vec::new(),
            methods: None,
            name: None,
        })
    }

    /// It, taking the tokens of one more authorization server, by its
    /// issuer.
    #[must_use]
    pub fn authorization_server(mut self, issuer: &str) -> Self {
        self.servers.push(issuer.to_owned());
        self
    }

    /// It, knowing one more scope a client may ask for.
    #[must_use]
    pub fn scope(mut self, scope: &str) -> Self {
        self.scopes.push(scope.to_owned());
        self
    }

    /// It, taking a token one more way: `header`, in the `Authorization`,
    /// or `body` or `query`, which RFC 6750 (sections 2.2 and 2.3) advises
    /// against.
    #[must_use]
    pub fn bearer_method(mut self, method: &str) -> Self {
        self.methods.get_or_insert_default().push(method.to_owned());
        self
    }

    /// It, named `name` to a person.
    #[must_use]
    pub fn named(mut self, name: &str) -> Self {
        self.name = Some(name.to_owned());
        self
    }

    /// Its metadata, as compact JSON: `resource`, `authorization_servers`,
    /// `scopes_supported`, `bearer_methods_supported` and `resource_name`,
    /// each it has, in that order.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where an authorization server is not an issuer a
    /// credential may be sent to, naming the member; and
    /// [`Reason::Setting`] where a scope is none RFC 6749 (section 3.3)
    /// writes, or a method is not one of the three RFC 6750 defines.
    pub fn document(&self) -> Result<String, Error> {
        issuers(&self.servers, self.http)?;
        let methods = self.methods.as_deref().unwrap_or_default();
        if !self.scopes.iter().all(|scope| is_scope(scope))
            || !methods
                .iter()
                .all(|method| matches!(method.as_str(), "header" | "body" | "query"))
        {
            return Err(Error::new(Reason::Setting));
        }
        let mut members = vec![("resource", New::from(self.resource.as_str()))];
        members.extend(
            [
                (SERVERS, self.servers.as_slice()),
                (SCOPES, self.scopes.as_slice()),
                (METHODS, methods),
            ]
            .into_iter()
            // A list with nothing in it is left out (RFC 9728, section 3.2).
            .filter(|(_, list)| !list.is_empty())
            .map(|(name, list)| (name, New::strings(list))),
        );
        if let Some(name) = &self.name {
            members.push(("resource_name", New::from(name.as_str())));
        }
        Ok(New::Object(members).compact())
    }

    /// Where its metadata is: `/.well-known/oauth-protected-resource`
    /// between its host and its path or query, a `/` that ends the host
    /// alone taken out (RFC 9728, section 3.1).
    #[must_use]
    pub fn metadata_url(&self) -> String {
        let (origin, tail) = parted(&self.resource);
        let tail = match tail.strip_prefix('/') {
            Some(rest) if rest.is_empty() || rest.starts_with('?') => rest,
            _ => tail,
        };
        format!("{origin}/.well-known/oauth-protected-resource{tail}")
    }

    /// The request for the metadata of `resource`: a `GET` of its
    /// [`metadata_url`](Self::metadata_url) that asks for JSON and reads at
    /// most [`MOST_ANSWER_BYTES`](crate::MOST_ANSWER_BYTES) of the answer.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new) says.
    pub fn request(resource: &str) -> Result<Request, Error> {
        Ok(WellKnown::fetching(Self::new(resource)?.metadata_url()))
    }

    /// The same, for a `resource` that may be plain `http` to any host.
    ///
    /// # Errors
    ///
    /// As [`new_allowing_http`](Self::new_allowing_http) says.
    pub fn request_allowing_http(resource: &str) -> Result<Request, Error> {
        let resource = Self::new_allowing_http(resource)?;
        Ok(WellKnown::fetching(resource.metadata_url()))
    }

    /// The metadata `response` gives for `resource`, which must name it as
    /// it was written, code point for code point (RFC 9728, section 3.3).
    ///
    /// `resource` is the identifier the metadata was asked for by, or the
    /// URL the API was asked at where its challenge said where the metadata
    /// is: a challenge that leads to the metadata of another API is so
    /// refused. Whether an authorization server it lists is one the client
    /// deals with is the client's to say, and what such a server says of
    /// itself is read with [`Metadata::read`](crate::Metadata::read).
    /// `signed_metadata` is passed over, as section 2.2 allows.
    ///
    /// # Errors
    ///
    /// [`Reason::RateLimited`], [`Reason::Busy`], [`Reason::Refused`] and
    /// [`Reason::TooLarge`] as [`Token::read`](crate::Token::read) answers them;
    /// [`Reason::Malformed`] where it is not one JSON object, each member
    /// once, of the types RFC 9728 gives them; [`Reason::Resource`] where
    /// it names no API or another; and [`Reason::Url`] where an
    /// authorization server is not an issuer a credential may be sent to,
    /// naming the member.
    pub fn read(response: &Response, resource: &str) -> Result<Self, Error> {
        Self::read_over(response, resource, Plain::Loopback)
    }

    /// The same, taking an API and authorization servers that are plain
    /// `http` to any host.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) says, but for plain `http`.
    pub fn read_allowing_http(response: &Response, resource: &str) -> Result<Self, Error> {
        Self::read_over(response, resource, Plain::Allowed)
    }

    /// The metadata `response` gives for `resource`, plain `http` where
    /// `http` says.
    fn read_over(response: &Response, resource: &str, http: Plain) -> Result<Self, Error> {
        let mut read = Self::over(resource, http)?;
        let document = answer::object(answer::body(response)?)?;
        let root = document.root();
        if text(&root, "resource")? != Some(resource) {
            return Err(Error::new(Reason::Resource));
        }
        let list = |name: &str| member(&root, name).map(|list| strings(&list)).transpose();
        read.servers = list(SERVERS)?.unwrap_or_default();
        issuers(&read.servers, http)?;
        read.scopes = list(SCOPES)?.unwrap_or_default();
        read.methods = list(METHODS)?;
        read.name = text(&root, "resource_name")?.map(str::to_owned);
        Ok(read)
    }

    /// Its identifier.
    #[must_use]
    pub fn resource(&self) -> &str {
        &self.resource
    }

    /// The issuers of the authorization servers whose tokens it takes.
    #[must_use]
    pub fn authorization_servers(&self) -> &[String] {
        &self.servers
    }

    /// The scopes it says it knows.
    #[must_use]
    pub fn scopes(&self) -> &[String] {
        &self.scopes
    }

    /// How it takes a token, `header`, `body` or `query`, where it says: an
    /// empty list is an API that takes no bearer token (RFC 9728, section
    /// 2).
    #[must_use]
    pub fn bearer_methods(&self) -> Option<&[String]> {
        self.methods.as_deref()
    }

    /// Its name to a person, where it says one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// That each of `servers` is an issuer a credential may be sent to.
fn issuers(servers: &[String], http: Plain) -> Result<(), Error> {
    servers.iter().try_for_each(|issuer| {
        secure(issuer, Tail::Path, http)
            .map(|_| ())
            .map_err(|error| error.at_endpoint(SERVERS))
    })
}

#[cfg(test)]
mod tests;
