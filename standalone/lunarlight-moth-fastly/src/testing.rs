//! What the tests of the modules share: a body that breaks off, and a
//! request as Fastly hands one over.

use std::io::{self, Read};

use http::{HeaderName, HeaderValue, Method, Version};

use crate::received::Received;

/// A body that breaks off whenever it is read, as one does whose client
/// went away; a request whose body must not be read is sent with it.
pub(crate) struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::ConnectionReset))
    }
}

/// A request of `method` to `url` over HTTP/1.1, with `headers` and `body`.
pub(crate) fn received<'h, R: Read>(
    method: &'h Method,
    url: &'h str,
    headers: &'h [(HeaderName, HeaderValue)],
    body: R,
) -> Received<'h, impl Iterator<Item = (&'h HeaderName, &'h HeaderValue)>, R> {
    Received {
        method,
        url,
        version: Version::HTTP_11,
        headers: headers.iter().map(|(name, value)| (name, value)),
        body,
    }
}
