//! A request as Fastly hands it over, made the `http` crate's request the
//! application answers.

use std::io::Read;
use std::net::IpAddr;

use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Uri, Version};
use lunarlight_moth::{Peer, Unread};

use crate::body;
use crate::unserved::Unserved;

/// A request as the host received it: its method, its URL, its version and
/// its headers as Fastly's library holds them, which are the `http` crate's
/// types, the address of the client that sent it, and its body, not yet
/// read.
///
/// The body is read through one type, so that reading it is one function
/// whatever the host hands over.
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
    pub(crate) body: Box<dyn Read + 'h>,
}

impl<'h, H> Received<'h, H>
where
    H: IntoIterator<Item = (&'h HeaderName, &'h HeaderValue)>,
{
    /// The request, with as much of its body as an application that reads
    /// at most `most` bytes of one is handed (`body::read`), or why there is
    /// none: one whose body broke off is the application's to refuse, by
    /// its head.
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
    pub(crate) fn request(
        mut self,
        most: Option<usize>,
    ) -> Result<Request<Result<Vec<u8>, Unread>>, Unserved> {
        let uri = Uri::try_from(self.url).map_err(|_| Unserved::Target)?;
        let mut headers = HeaderMap::new();
        for (name, value) in self.headers {
            headers.append(name.clone(), value.clone());
        }
        let body = body::read(self.body.as_mut(), &headers, most).map_err(|_| Unread::Broken);
        let mut request = Request::new(body);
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
