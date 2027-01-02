//! A request and a response handed to and from the `http` crate's types,
//! for a server built on that crate, which receives its requests and sends
//! its answers as them.
//!
//! The two crates hold a message differently, and each step across says
//! what it does with the difference:
//!
//! - A request received names its URL in parts, its target in the request
//!   line and its host in `Host` or in the target, and its scheme by the
//!   connection it came on, which only the server knows. RFC 9110 §7.1
//!   puts them together as one URL, and that URL is the request's here: a
//!   request that names no one host, or a host two readers of a URL would
//!   read apart, is refused, so a guard that reads `Host` and a router that
//!   reads the target see one host.
//! - A header's value is bytes in the `http` crate and text here. Each
//!   byte is read as the character of its own number, as WHATWG's Fetch
//!   standard reads a header (its "isomorphic decode"), so a value past
//!   ASCII, which RFC 9110 §5.5 lets a message carry as opaque bytes,
//!   comes back as the bytes it arrived as, and a script on `fetch` reads
//!   the same text.
//! - What only a [`Request`] holds, how much of an answer it reads, the
//!   addresses it may connect to, how long that connection may take and
//!   whether it may be sent again, has no place in an `http` request, and
//!   stays with the caller, who reads it before the request is handed
//!   over.
//! - The `http` crate prints what it holds. A value held here as a secret
//!   goes across marked sensitive, which that crate's `Debug` does not
//!   show, but a URL and a body go as they are: so handing a request or a
//!   response over is [`expose_http`](Request::expose_http), as any other
//!   way of writing a secret out is an `expose`.

use std::fmt;

use http::header::{HOST, HeaderMap, HeaderName, HeaderValue};
use http::uri::{PathAndQuery, Scheme};
use http::{StatusCode, Uri};

use crate::base::{agreed, has_login, led, origin_of};
use crate::capped::TooLong;
use crate::headers::{HeaderError, HeaderKind, Headers, isomorphic, isomorphic_bytes};
use crate::method::Method;
use crate::request::Request;
use crate::response::Response;
use crate::shown::ShownHeaders;

/// What the path and query of a URL a request was received at are named,
/// where its origin is shown and the rest held as a secret: a query may
/// carry a token.
const RECEIVED: &str = "the target of a request received";

impl Request {
    /// The request a server built on the `http` crate received, as a
    /// [`Request`]: its URL put together from the target, the `Host` and
    /// `scheme`, the scheme of the connection it arrived on, as RFC 9110
    /// §7.1 puts a target URI together.
    ///
    /// The target's own scheme and authority, where it is written in
    /// absolute form or arrived over HTTP/2, are taken before `scheme` and
    /// `Host`, as RFC 9112 §3.2.2 takes them; a `Host` that names another
    /// origin than the target's is refused rather than passed over, so no
    /// later reader of `Host` finds a host the URL does not name. The URL
    /// shows its origin and holds the rest as a secret, its headers are
    /// held as headers received are, a secret but for those of `shown`,
    /// which is [`ShownHeaders::STANDARD`] where nobody chose, and its body
    /// is sealed: nobody here knows whether a body received holds a
    /// password. It asks for no ceiling of its own on an answer, is held to
    /// no address and is not said to be repeatable, as a new request is.
    ///
    /// The body is whatever the server collected, within its own limit:
    /// `Vec<u8>`, `bytes::Bytes` or a `String`.
    ///
    /// # Errors
    ///
    /// [`ConversionError::Method`] where its method is none of the six
    /// [`Method`] names, which RFC 9110 §9.1 has a server answer `501`;
    /// [`ConversionError::Target`] where its target is no path from the
    /// root, or the scheme is neither `http` nor `https`;
    /// [`ConversionError::Host`] where it has no `Host` and no authority,
    /// more than one `Host` (RFC 9112 §3.2), a host that cannot be read or
    /// that readers of a URL would read apart, or a `Host` that names
    /// another origin than the target; and [`ConversionError::Login`] where
    /// either carries a login, which RFC 9110 §4.2.4 refuses in an `http`
    /// URL. A server answers each but the first with `400`.
    pub fn from_http<B: Into<Vec<u8>>>(
        request: http::Request<B>,
        scheme: &Scheme,
        shown: &ShownHeaders,
    ) -> Result<Self, ConversionError> {
        let (parts, body) = request.into_parts();
        let method = method_of(&parts.method).ok_or(ConversionError::Method)?;
        let url = target_url(&parts.uri, &parts.headers, scheme)?;
        let mut request = Self::new(method, led(&url, RECEIVED));
        request.headers = Headers::from_http(&parts.headers, shown);
        request.body = body.into();
        request.sealed = true;
        Ok(request)
    }

    /// The request as the `http` crate holds one, for a client or a test
    /// built on it: its method, its URL, its headers and its body, and
    /// nothing else. What it reads of an answer, the addresses it is held
    /// to, how long its connection may take and whether it repeats stay
    /// with the caller, who reads them first.
    ///
    /// Each header goes in the order it was given, but that the `http`
    /// crate's map keeps the values of one name together, after the first
    /// value of the name before them. A value held as a secret goes marked
    /// sensitive, which that crate does not print; the URL and the body go
    /// as they are, and are printed by its `Debug`, so this is an `expose`.
    ///
    /// # Errors
    ///
    /// [`ConversionError::Header`] where [`Request::unsendable`] names a
    /// header no client sends, [`ConversionError::Login`] where the URL
    /// carries a login (RFC 9110 §4.2.4), and [`ConversionError::Target`]
    /// where it is not an `http` or `https` URL whose host every reader
    /// finds, or the `http` crate reads no URI in it.
    pub fn expose_http(self) -> Result<http::Request<Vec<u8>>, ConversionError> {
        let headers = header_map(&self.headers, Headers::unwritable)?;
        let url = self.url.expose();
        if has_login(&url) {
            return Err(ConversionError::Login);
        }
        let uri = agreed(&url)
            .and_then(|_| Uri::try_from(url.as_str()).ok())
            .ok_or(ConversionError::Target)?;
        let mut request = http::Request::new(self.body);
        *request.method_mut() = http::Method::from(self.method);
        *request.uri_mut() = uri;
        *request.headers_mut() = headers;
        Ok(request)
    }
}

impl Response {
    /// The response as the `http` crate holds one, for a server built on
    /// it to send: its status, its headers and its body.
    ///
    /// Its headers are held to RFC 9110's rule, as a response passed on
    /// from elsewhere may carry a value past ASCII, and each value goes as
    /// the bytes it was read as: a character past `U+00FF`, which no byte
    /// is, is refused. They go in the order they were given, but that the
    /// `http` crate's map keeps the values of one name together. A value
    /// held as a secret goes marked sensitive; the body goes as it is, and
    /// is printed by the `http` crate's `Debug`, so this is an `expose`.
    ///
    /// # Errors
    ///
    /// [`ConversionError::Status`] where the status is not from 100 to 999,
    /// [`ConversionError::Header`] where a header given could not be
    /// written as one header, or one held is no header of RFC 9110 or holds
    /// a character past `U+00FF`, and [`ConversionError::Body`] where the
    /// body was longer than the [`most`](Response::most) bytes of it that
    /// were read: an answer handed on without it would say it was empty.
    pub fn expose_http(self) -> Result<http::Response<Vec<u8>>, ConversionError> {
        let status = StatusCode::from_u16(self.status)
            .ok()
            .ok_or(ConversionError::Status)?;
        let headers = header_map(&self.headers, Headers::malformed)?;
        let body = self
            .body
            .ok_or(ConversionError::Body(TooLong::new(self.most)))?;
        let mut response = http::Response::new(body);
        *response.status_mut() = status;
        *response.headers_mut() = headers;
        Ok(response)
    }
}

/// The response a client built on the `http` crate was answered with: its
/// status, its headers held as headers received are, and its whole body.
impl<B: Into<Vec<u8>>> From<http::Response<B>> for Response {
    fn from(response: http::Response<B>) -> Self {
        let (parts, body) = response.into_parts();
        Self::new(parts.status.as_u16(), Headers::from(&parts.headers), body)
    }
}

impl Headers {
    /// The headers a server or a client built on the `http` crate received,
    /// those of `shown` shown where they are printed, as
    /// [`received_bytes_showing`](Self::received_bytes_showing) holds them:
    /// each value's bytes read as the characters of their own numbers. The
    /// values of one name come together, as that crate's map keeps them.
    #[must_use]
    pub fn from_http(map: &HeaderMap, shown: &ShownHeaders) -> Self {
        let headers = map
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_bytes()));
        Self::received_bytes_showing(headers, shown)
    }
}

/// As [`Headers::from_http`] holds them, the [standard](ShownHeaders::STANDARD)
/// ones shown.
impl From<&HeaderMap> for Headers {
    fn from(map: &HeaderMap) -> Self {
        Self::from_http(map, &ShownHeaders::STANDARD)
    }
}

impl From<Method> for http::Method {
    fn from(method: Method) -> Self {
        match method {
            Method::Get => Self::GET,
            Method::Head => Self::HEAD,
            Method::Post => Self::POST,
            Method::Put => Self::PUT,
            Method::Patch => Self::PATCH,
            Method::Delete => Self::DELETE,
        }
    }
}

/// The method `method` is, where it is one of the six this crate names. A
/// method is compared as it is written, as RFC 9110 §9.1 has it.
fn method_of(method: &http::Method) -> Option<Method> {
    [
        Method::Get,
        Method::Head,
        Method::Post,
        Method::Put,
        Method::Patch,
        Method::Delete,
    ]
    .into_iter()
    .find(|known| known.as_str() == method.as_str())
}

/// The URL a request with `uri` and `headers` was received at, on a
/// connection of `scheme`.
fn target_url(uri: &Uri, headers: &HeaderMap, scheme: &Scheme) -> Result<String, ConversionError> {
    let named = uri.scheme().unwrap_or(scheme).as_str();
    let scheme = ["http", "https"]
        .into_iter()
        .find(|known| named.eq_ignore_ascii_case(known))
        .ok_or(ConversionError::Target)?;
    // A target in absolute form with no path has the root's, as RFC 9112
    // §3.2.2 has it, and the `http` crate answers it so; one in authority
    // form or asterisk form names none.
    let target = uri.path_and_query().map_or("", PathAndQuery::as_str);
    if !target.starts_with('/') {
        return Err(ConversionError::Target);
    }
    let mut hosts = headers.get_all(HOST).iter();
    let host = hosts.next();
    if hosts.next().is_some() {
        return Err(ConversionError::Host);
    }
    let at = |authority: &str| format!("{scheme}://{authority}");
    // A `Host` with a `/`, a `?` or a `#` in it would end before them, and
    // the rest be read as a path: it is held to an authority's own bytes.
    // The target's authority, which the `http` crate read, holds none.
    let host = match host.map(|host| isomorphic(host.as_bytes())) {
        Some(host) => {
            if host.contains(['/', '?', '#']) {
                return Err(ConversionError::Host);
            }
            Some(at(&host))
        }
        None => None,
    };
    if host.as_deref().is_some_and(has_login) {
        return Err(ConversionError::Login);
    }
    let url = match (uri.authority(), host) {
        (Some(authority), Some(host)) => {
            // Where either has no origin, the URL has none either, and
            // is refused below.
            let url = at(authority.as_str());
            if origin_of(&url) != origin_of(&host) {
                return Err(ConversionError::Host);
            }
            url
        }
        (Some(authority), None) => at(authority.as_str()),
        (None, Some(host)) => host,
        (None, None) => return Err(ConversionError::Host),
    };
    if has_login(&url) {
        return Err(ConversionError::Login);
    }
    if agreed(&url).is_none() {
        return Err(ConversionError::Host);
    }
    Ok(format!("{url}{target}"))
}

/// `headers` as the `http` crate's map, each held to `rule` and each value
/// the bytes of its characters' own numbers; the first header given that
/// was refused, or else the first that `rule` refuses or that holds a
/// character past `U+00FF`, where there is one.
fn header_map(
    headers: &Headers,
    rule: fn(&str, &str) -> Option<HeaderError>,
) -> Result<HeaderMap, ConversionError> {
    if let Some(fault) = headers.refused() {
        return Err(ConversionError::Header(fault.clone()));
    }
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        let text = value.expose();
        let refused = |fault: HeaderError| ConversionError::Header(fault.in_value(value));
        if let Some(fault) = rule(name, &text) {
            return Err(refused(fault));
        }
        let bytes = isomorphic_bytes(&text)
            .map_err(|at| refused(HeaderError::new(HeaderKind::Value, at)))?;
        // Neither refuses a header `rule` takes: each rule is RFC 9110's,
        // and these are no stricter.
        let written = HeaderName::from_bytes(name.as_bytes())
            .ok()
            .zip(HeaderValue::from_bytes(&bytes).ok());
        let (name, mut written) = written.ok_or(ConversionError::Header(HeaderError::new(
            HeaderKind::Name,
            0,
        )))?;
        written.set_sensitive(value.holds_secret());
        map.append(name, written);
    }
    Ok(map)
}

/// Why a request or a response could not be handed between this crate and
/// the `http` crate's types. It names what is wrong and never what was
/// written, which may hold a credential.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ConversionError {
    /// The request's method is none of the six [`Method`] names.
    Method,
    /// The request's target is no path from the root of an `http` or
    /// `https` URL, or the URL is no such URL whose host every reader
    /// finds, or no URI the `http` crate reads.
    Target,
    /// The request names no one host it can be read at.
    Host,
    /// The URL or the `Host` carries a login.
    Login,
    /// A header could not be written as one header.
    Header(HeaderError),
    /// The status is not a number from 100 to 999.
    Status,
    /// The response has no body, as its body was longer than the most
    /// bytes of it that were read, which it names.
    Body(TooLong),
}

impl ConversionError {
    /// The kind of the error, in `snake_case`: a header's own kind, `name`
    /// or `value`, for a header that could not be written.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Method => "method",
            Self::Target => "target",
            Self::Host => "host",
            Self::Login => "login",
            Self::Header(fault) => fault.kind(),
            Self::Status => "status",
            Self::Body(_) => "body",
        }
    }
}

impl fmt::Display for ConversionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Method => {
                "the request's method is none of GET, HEAD, POST, PUT, PATCH and DELETE"
            }
            Self::Target => {
                "the request's target is no path from the root of an http or https URL whose \
                 host every reader finds"
            }
            Self::Host => {
                "the request names no one host: it has no Host and no authority, more than one \
                 Host, a host that cannot be read, or a Host that names another than its target"
            }
            Self::Login => "the URL carries a login, which an http or https URL may not",
            Self::Header(fault) => return fmt::Display::fmt(fault, f),
            Self::Status => "the status is not a number from 100 to 999",
            Self::Body(refused) => {
                return write!(
                    f,
                    "the response's body was longer than was read{}, so it has none",
                    refused.clause()
                );
            }
        })
    }
}

impl std::error::Error for ConversionError {}

#[cfg(test)]
mod tests;
