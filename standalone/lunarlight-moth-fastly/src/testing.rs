//! What the tests of the modules share: a body that breaks off, a request as
//! Fastly hands one over, and a future that yields.

use std::future::poll_fn;
use std::io::{self, Read};
use std::iter::Map;
use std::slice;
use std::task::Poll;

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

/// Waits once, having woken itself, as a future that lets others run does.
pub(crate) async fn yielded() {
    let mut waited = false;
    poll_fn(|context| {
        if waited {
            return Poll::Ready(());
        }
        waited = true;
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// A request of `method` to `url` over HTTP/1.1, with `headers` and `body`.
pub(crate) fn received<'h>(
    method: &'h Method,
    url: &'h str,
    headers: &'h [(HeaderName, HeaderValue)],
    body: impl Read + Send + 'static,
) -> Received<'h, Pairs<'h>> {
    Received {
        method,
        url,
        version: Version::HTTP_11,
        headers: headers.iter().map(pair),
        client: None,
        body: Box::new(body),
    }
}

/// The headers of a request the tests make, as Fastly's library hands them
/// over: one type, whatever the body, so a request is served through one
/// instantiation of the host's code, which is measured whole.
pub(crate) type Pairs<'h> = Map<
    slice::Iter<'h, (HeaderName, HeaderValue)>,
    fn(&'h (HeaderName, HeaderValue)) -> (&'h HeaderName, &'h HeaderValue),
>;

/// A header, as a name and a value apart.
fn pair((name, value): &(HeaderName, HeaderValue)) -> (&HeaderName, &HeaderValue) {
    (name, value)
}
