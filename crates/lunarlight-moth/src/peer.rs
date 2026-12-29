//! The address a request came from, which its host knows and the request
//! does not say.

use core::net::{IpAddr, SocketAddr};

use http::HeaderMap;
use http::request::Parts;

use crate::cors::once;

/// How many of an IPv6 address's sixteen bits are its network's, which a
/// subject is kept by: a network is handed a `/64`, and each of its
/// devices may draw any address in it, so a limit by the whole address is
/// no limit.
const NETWORK_GROUPS: usize = 4;

/// The address of the client a request came from, as its host saw it.
///
/// A request does not say where it came from. Its host knows, from the
/// connection it arrived on or from what its platform tells it, and puts
/// this beside the request, in its extensions, before the application
/// answers it: a native process the address that connected, Lambda the
/// `sourceIp` of its event, Fastly the client's address, and Workers and
/// Spin the header their platform sets, `CF-Connecting-IP` and
/// `spin-client-addr`, which it writes over whatever the client sent.
/// A header any client may write is read by none: an address a request
/// names of itself is the request's to choose. Where the address is a
/// proxy's that [`App::trusting`](crate::App::trusting) names, the pipeline
/// puts the client that proxy says in its place before anything reads it.
///
/// A rate limit holds each client to its [`subject`](Self::subject), and
/// a handler takes it as an `Option<Peer>`, `None` where the host knows of
/// none.
///
/// ```
/// use std::net::{IpAddr, Ipv6Addr};
///
/// use http::HeaderMap;
/// use lunarlight_moth::Peer;
///
/// let mut headers = HeaderMap::new();
/// headers.insert("spin-client-addr", "[2001:db8::7]:52341".parse()?);
/// let peer = Peer::from_header(&headers, "spin-client-addr").ok_or("no peer")?;
/// assert_eq!(peer.address(), IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 7)));
/// assert_eq!(peer.subject(), "2001:db8:0:0::/64");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Peer(IpAddr);

impl Peer {
    /// The client at `address`, an IPv4 address mapped into IPv6 read as
    /// the IPv4 address it maps, as a socket that listens on both families
    /// hands one over.
    #[must_use]
    pub fn new(address: IpAddr) -> Self {
        Self(address.to_canonical())
    }

    /// The client the header `name` of `headers` names, where it is sent
    /// once and names an address, alone or with its port: what a host
    /// reads where its platform says where a request came from in a
    /// header of its own.
    #[must_use]
    pub fn from_header(headers: &HeaderMap, name: &str) -> Option<Self> {
        let value = once(headers, name)?.trim();
        let address = value
            .parse::<IpAddr>()
            .ok()
            .or_else(|| value.parse::<SocketAddr>().ok().map(|socket| socket.ip()))?;
        Some(Self::new(address))
    }

    /// The client its host put beside `request`, where it put one.
    #[must_use]
    pub fn of(request: &Parts) -> Option<Self> {
        request.extensions.get::<Self>().copied()
    }

    /// Its address.
    #[must_use]
    pub const fn address(self) -> IpAddr {
        self.0
    }

    /// What a limit holds it to: an IPv4 address whole, and an IPv6
    /// address by the `/64` it is in, as each device of a network may
    /// draw any address of its `/64`.
    #[must_use]
    pub fn subject(self) -> String {
        match self.0 {
            IpAddr::V4(address) => address.to_string(),
            IpAddr::V6(address) => {
                let groups: Vec<String> = address
                    .segments()
                    .iter()
                    .take(NETWORK_GROUPS)
                    .map(|group| format!("{group:x}"))
                    .collect();
                format!("{}::/64", groups.join(":"))
            }
        }
    }

    /// The [`subject`](Self::subject) of the client of `request`, where
    /// its host put one beside it: what a rate limit by the client's
    /// address is handed, as `Peer::subject_of`.
    #[must_use]
    pub fn subject_of(request: &Parts) -> Option<String> {
        Self::of(request).map(Self::subject)
    }
}

/// Beside a request, that its connection to the host is over TLS the host
/// ended itself, or that its runtime says was.
///
/// The host puts it there, as it puts a [`Peer`], and a request cannot,
/// unless its host names a header a client can write
/// ([`TrustedHeaders::scheme`](crate::handover::TrustedHeaders::scheme)). An application then answers with `Strict-Transport-Security` on
/// that connection and need not say it is served over TLS, as one served both
/// so and in plain text could not. What a trusted proxy says of the client's
/// connection comes first, as the one to the host is then the proxy's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encrypted;

#[cfg(test)]
mod tests {
    use core::net::{Ipv4Addr, Ipv6Addr};

    use http::Request;

    use super::*;

    #[test]
    fn a_header_names_an_address_alone_or_with_its_port_and_once() {
        let read = |values: &[&str]| {
            let mut headers = HeaderMap::new();
            for value in values {
                headers.append("cf-connecting-ip", value.parse().unwrap());
            }
            Peer::from_header(&headers, "cf-connecting-ip").map(Peer::address)
        };
        let seven = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7));
        assert_eq!(read(&["192.0.2.7"]), Some(seven));
        assert_eq!(read(&[" 192.0.2.7 "]), Some(seven));
        assert_eq!(read(&["192.0.2.7:443"]), Some(seven));
        assert_eq!(read(&["::ffff:192.0.2.7"]), Some(seven));
        assert_eq!(
            read(&["[2001:db8::1]:80"]),
            Some("2001:db8::1".parse().unwrap())
        );
        assert_eq!(read(&[]), None);
        assert_eq!(read(&["192.0.2.7", "192.0.2.8"]), None);
        assert_eq!(read(&["192.0.2.7, 192.0.2.8"]), None);
        assert_eq!(read(&["somewhere.example"]), None);
    }

    #[test]
    fn a_subject_is_an_ipv4_address_whole_and_an_ipv6_address_by_its_network() {
        let four = Peer::new(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7)));
        assert_eq!(four.subject(), "192.0.2.7");
        let six = |last| {
            Peer::new(IpAddr::V6(Ipv6Addr::new(
                0x2001, 0xdb8, 0xa, 0xb, 1, 2, 3, last,
            )))
        };
        assert_eq!(six(1).subject(), "2001:db8:a:b::/64");
        assert_eq!(six(1).subject(), six(2).subject());
        let mapped = Peer::new(IpAddr::V6(Ipv4Addr::new(192, 0, 2, 7).to_ipv6_mapped()));
        assert_eq!(mapped, four);
    }

    #[test]
    fn the_client_is_read_from_beside_the_request() {
        let (mut parts, ()) = Request::new(()).into_parts();
        assert_eq!(Peer::subject_of(&parts), None);
        parts
            .extensions
            .insert(Peer::new(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert_eq!(Peer::subject_of(&parts).as_deref(), Some("127.0.0.1"));
    }
}
