//! A request as Fastly hands it over, made the `http` crate's request the
//! application answers.

use std::io::Read;
use std::net::IpAddr;

use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Uri, Version};
use lunarlight_moth::Peer;

use crate::unserved::Unserved;

/// A request as the host received it: its method, its URL, its version and
/// its headers as Fastly's library holds them, which are the `http` crate's
/// types, the address of the client that sent it, and its body, not yet
/// read.
///
/// The body is read through one type, so that reading it is one function
/// whatever the host hands over, and one that outlives the call it was handed
/// over in, as a handler that reads it itself is given it.
pub(crate) struct Received<'h, H> {
    /// Its method.
    pub(crate) method: &'h Method,
    /// Its whole URL, as Fastly writes it: scheme, host, path and query.
    pub(crate) url: &'h str,
    /// The version of HTTP it arrived over.
    pub(crate) version: Version,
    /// Its headers, in the order they arrived.
    pub(crate) headers: H,
    /// The address of its client, where Fastly names one.
    pub(crate) client: Option<IpAddr>,
    /// Its body.
    pub(crate) body: Waiting,
}

/// A body not yet read, which a handler that takes it piece by piece reads
/// itself.
pub(crate) type Waiting = Box<dyn Read + Send>;

impl<'h, H> Received<'h, H>
where
    H: IntoIterator<Item = (&'h HeaderName, &'h HeaderValue)>,
{
    /// The request, its body not yet read.
    ///
    /// Its target is its whole URL, as a request a proxy forwards names
    /// one: the application routes by its path, and its host stays readable
    /// beside it. Each header is kept, the values of one name in the order
    /// they arrived, and the [`Peer`] of its client is put beside it, for
    /// the application's rate limits.
    ///
    /// # Errors
    ///
    /// [`Unserved::Target`] where its URL is no URI the `http` crate reads.
    pub(crate) fn request(self) -> Result<Request<Waiting>, Unserved> {
        let uri = Uri::try_from(self.url).map_err(|_| Unserved::Target)?;
        let mut headers = HeaderMap::new();
        for (name, value) in self.headers {
            headers.append(name.clone(), value.clone());
        }
        let mut request = Request::new(self.body);
        *request.method_mut() = self.method.clone();
        *request.uri_mut() = uri;
        *request.version_mut() = self.version;
        *request.headers_mut() = headers;
        if let Some(client) = self.client {
            request.extensions_mut().insert(Peer::new(client));
        }
        Ok(request)
    }
}

#[cfg(test)]
mod tests;
