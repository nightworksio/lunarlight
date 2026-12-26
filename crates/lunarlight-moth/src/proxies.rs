//! The proxies an application is behind, whose word on who sent a request
//! it takes.

use http::request::Parts;
use lunarlight_http::Headers;
use lunarlight_http::proxy::{self, Forwarding, Range};

use crate::peer::Peer;

/// The proxies an application trusts to say whom a request came from, and
/// the header they say it in.
///
/// Behind a proxy, the address a request arrives from is the proxy's, and
/// the client's is in a header the proxy adds to. A client may write the
/// same header, so it is read only where the connection comes from a range
/// the application names here, and from the end the last proxy wrote: the
/// client is the last address no range holds. What a client wrote before it
/// is never reached, so a client that forges the header chooses no address
/// of its own.
///
/// No proxy is trusted unless the application names it, with
/// [`App::trusting`](crate::App::trusting). A range is as narrow as the
/// proxies are: every machine in it may say what it likes of who sent a
/// request.
///
/// ```
/// use lunarlight_http::proxy::{Forwarding, Range};
/// use lunarlight_moth::{App, TrustedProxies};
///
/// let balancers = TrustedProxies::new(Forwarding::Forwarded, ["10.0.0.0/8".parse::<Range>()?]);
/// let app = App::new(()).trusting(balancers);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedProxies {
    forwarding: Forwarding,
    ranges: Vec<Range>,
}

impl TrustedProxies {
    /// The proxies whose addresses are in `ranges`, each of which says in
    /// `forwarding` where a request came from.
    ///
    /// The header is named and never guessed: a proxy that writes one
    /// passes on the other as its client wrote it.
    #[must_use]
    pub fn new(forwarding: Forwarding, ranges: impl IntoIterator<Item = Range>) -> Self {
        Self {
            forwarding,
            ranges: ranges.into_iter().collect(),
        }
    }

    /// Puts the client these proxies name beside `request`, in place of the
    /// address it arrived from, and answers whether they say the client's
    /// connection is over TLS, or `None` where they do not say.
    ///
    /// A request its host put no address beside came from nowhere that is
    /// trusted, and is left as it is.
    pub(crate) fn settle(&self, request: &mut Parts) -> Option<bool> {
        let arrived = Peer::of(request)?;
        let headers = Headers::from(&request.headers);
        let client = proxy::client(arrived.address(), &headers, self.forwarding, &self.ranges);
        request.extensions.insert(Peer::new(client.address()));
        client
            .proto()
            .map(|proto| proto.eq_ignore_ascii_case("https"))
    }
}

#[cfg(test)]
mod tests;
