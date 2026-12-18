//! A request as Spin hands it over, made the `http` crate `Request` the
//! application answers.

use std::fmt;

use http::header::{HOST, HeaderName, HeaderValue};
use http::uri::{Authority, PathAndQuery, Scheme, Uri};
use http::{Method, Request};
use lunarlight_moth::Peer;

/// The field Spin names a request's client in, its address and its port.
/// Spin replaces a header of that name a client sends, so a client cannot
/// name itself another. It is the address that connected to Spin, so
/// behind a proxy it is the proxy's.
const CLIENT_ADDR: &str = "spin-client-addr";

/// What a request's head is, as `wasi:http` hands it over: its method by
/// name, the scheme and the authority it was sent to where the host says,
/// its target, and its fields in the order they came.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Head {
    /// The method's name, as `GET` or a method of the request's own.
    pub(crate) method: String,
    /// The scheme of the connection it arrived on, where the host says.
    pub(crate) scheme: Option<String>,
    /// The host and port it was sent to, where the host says.
    pub(crate) authority: Option<String>,
    /// Its path and query, where it has one.
    pub(crate) target: Option<String>,
    /// Each field's name and value.
    pub(crate) fields: Vec<(String, Vec<u8>)>,
}

/// The method and the names of the fields: a value, the target's query or
/// the authority's login may carry a credential.
impl fmt::Debug for Head {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.fields.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Head")
            .field("method", &self.method)
            .field("fields", &names)
            .finish_non_exhaustive()
    }
}

/// Why a request Spin handed over is no `http` request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Unreceived {
    /// Its method's name is no method's.
    Method,
    /// Its scheme, its authority or its target is no part of a URI.
    Target,
    /// A field's name or value is none the `http` crate holds.
    Field,
}

/// What was wrong, and never the part that was: it is the sender's, and
/// may carry anything.
impl fmt::Display for Unreceived {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Method => "its method is no method's name",
            Self::Target => "its scheme, its authority or its target is no part of a URI",
            Self::Field => "a field's name or value is none a request holds",
        })
    }
}

impl std::error::Error for Unreceived {}

impl Head {
    /// Whether it asks for a `HEAD`, whose answer is sent with no body and
    /// with no length of the body its `GET` would have.
    pub(crate) fn is_head(&self) -> bool {
        self.method == "HEAD"
    }

    /// The request of this head and `body`, as the `http` crate holds one.
    ///
    /// Its URI is whole, its scheme and its authority before its target,
    /// where the host names both, as RFC 9110 §7.1 puts a target URI
    /// together; it is the target alone where the host names either not.
    /// A target that is missing is `/`. A request with no `Host` field
    /// gains one of its authority, as every request in HTTP/1.1 has one,
    /// so that whatever reads `Host` reads the authority it was sent to.
    /// The [`Peer`] its `spin-client-addr` names is put beside it, for the
    /// application's rate limits.
    pub(crate) fn request(self, body: Vec<u8>) -> Result<Request<Vec<u8>>, Unreceived> {
        let method = Method::from_bytes(self.method.as_bytes()).map_err(|_| Unreceived::Method)?;
        let target = self.target.as_deref().unwrap_or("/");
        let target = PathAndQuery::try_from(target).map_err(|_| Unreceived::Target)?;
        let uri = match (&self.scheme, &self.authority) {
            (Some(scheme), Some(authority)) => Uri::builder()
                .scheme(Scheme::try_from(scheme.as_str()).map_err(|_| Unreceived::Target)?)
                .authority(Authority::try_from(authority.as_str()).map_err(|_| Unreceived::Target)?)
                .path_and_query(target)
                .build(),
            _ => Uri::builder().path_and_query(target).build(),
        }
        .map_err(|_| Unreceived::Target)?;
        let mut request = Request::new(body);
        *request.method_mut() = method;
        *request.uri_mut() = uri;
        let headers = request.headers_mut();
        for (name, value) in self.fields {
            let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| Unreceived::Field)?;
            let value = HeaderValue::from_bytes(&value).map_err(|_| Unreceived::Field)?;
            headers.append(name, value);
        }
        if !headers.contains_key(HOST)
            && let Some(authority) = &self.authority
        {
            let value = HeaderValue::from_str(authority).map_err(|_| Unreceived::Field)?;
            headers.insert(HOST, value);
        }
        if let Some(peer) = Peer::from_header(headers, CLIENT_ADDR) {
            request.extensions_mut().insert(peer);
        }
        Ok(request)
    }
}

#[cfg(test)]
mod tests;
