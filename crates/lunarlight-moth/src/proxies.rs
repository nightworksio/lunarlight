//! The proxies an application is behind, whose word on who sent a request
//! it takes.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

use http::HeaderMap;
use http::request::Parts;
use lunarlight_http::Headers;
use lunarlight_http::proxy::{self, Forwarding};
use lunarlight_ip::Range;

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
/// use lunarlight_http::proxy::Forwarding;
/// use lunarlight_ip::Range;
/// use lunarlight_moth::{App, TrustedProxies};
///
/// let balancers = TrustedProxies::new(Forwarding::Forwarded, ["10.0.0.0/8".parse::<Range>()?])?;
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
    ///
    /// # Errors
    ///
    /// [`ProxiesError::Nobody`] where there is no range, and
    /// [`ProxiesError::Everybody`] where one is every address there is: the
    /// header would then be read to the end a client writes itself, and
    /// every client be believed.
    pub fn new(
        forwarding: Forwarding,
        ranges: impl IntoIterator<Item = Range>,
    ) -> Result<Self, ProxiesError> {
        let ranges: Vec<Range> = ranges.into_iter().collect();
        if ranges.is_empty() {
            return Err(ProxiesError::Nobody);
        }
        match ranges.iter().position(everybody) {
            Some(at) => Err(ProxiesError::Everybody { at }),
            None => Ok(Self { forwarding, ranges }),
        }
    }

    /// Whether `address` is one of these proxies'.
    #[must_use]
    pub fn hold(&self, address: IpAddr) -> bool {
        self.ranges.iter().any(|range| range.contains(address))
    }

    /// The client these proxies name of a request of `headers` that arrived
    /// from `arrived`, which is the client itself where it is none of them:
    /// what a host that counts what each client holds of it asks, before the
    /// application is handed the request.
    #[must_use]
    pub fn client(&self, arrived: Peer, headers: &HeaderMap) -> Peer {
        let headers = Headers::from(headers);
        let client = proxy::client(arrived.address(), &headers, self.forwarding, &self.ranges);
        Peer::new(client.address())
    }

    /// Whether a request of `headers` was passed on by one of these proxies as
    /// it says itself: the header they name a client in is there, whatever it
    /// holds.
    ///
    /// A proxy's own request, such as one that asks after a host's health, has
    /// none. One that has it, and for which [`client`](Self::client) answers a
    /// proxy all the same, came from somebody it does not tell: a client that
    /// writes half an element has what the proxy adds after it unread.
    #[must_use]
    pub fn passed_on(&self, headers: &HeaderMap) -> bool {
        headers.contains_key(self.forwarding.name())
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

/// Whether `range` is every address of its family. The block IPv4 is mapped
/// into IPv6 by, `::ffff:0:0/96`, holds each IPv4 address as `0.0.0.0/0` does,
/// so one that holds the first and the last of them holds them all.
fn everybody(range: &Range) -> bool {
    let ends = [Ipv4Addr::UNSPECIFIED, Ipv4Addr::BROADCAST];
    range.prefix() == 0 || ends.iter().all(|end| range.contains((*end).into()))
}

/// Why the proxies an application is behind cannot be trusted as they are
/// named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProxiesError {
    /// None is named, so no header would ever be read.
    Nobody,
    /// One range is every address of its family.
    Everybody {
        /// Which of them, the first being 0.
        at: usize,
    },
}

impl ProxiesError {
    /// Its kind, in `snake_case`: `nobody` or `everybody`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Nobody => "nobody",
            Self::Everybody { .. } => "everybody",
        }
    }
}

impl fmt::Display for ProxiesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nobody => f.write_str("no trusted proxy is named"),
            Self::Everybody { at } => write!(
                f,
                "the trusted proxy at {at} is every address there is, so any client would be believed"
            ),
        }
    }
}

impl std::error::Error for ProxiesError {}

#[cfg(test)]
mod tests;
