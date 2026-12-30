//! What the proxies in front of a server say of the requests they pass on,
//! and the headers that belong to one connection and no further.
//!
//! A server behind a proxy is connected to by the proxy, so the address it
//! sees is the proxy's, and the client's is in a header the proxy writes:
//! `Forwarded` (RFC 7239) or `X-Forwarded-For`, which no RFC defines and
//! every proxy writes. Each proxy appends the address it was connected
//! from, so the list reads from the first client on the left to the last
//! proxy on the right, and anyone may write whatever they like into it
//! before it reaches the first proxy. So the list is believed from the
//! right, one hop at a time, and only so far as the proxies a caller
//! trusts wrote it: [`client`] walks it from the address that connected,
//! while that address is a proxy the caller trusts, and stops at the first
//! address that is not, which is the client that proxy saw. A caller names
//! the one header its proxies write, as [`Forwarding`]: reading both lets
//! a client write the one the proxies leave alone.
//!
//! A proxy drops the headers of one connection as it passes a message on
//! (RFC 9110 §7.6.1): the ones [`HOP_BY_HOP`] names, and every header the
//! message's `Connection` lists. [`end_to_end`] leaves them out, but for
//! those [`END_TO_END`] names: a client that lists `Authorization` or
//! `X-Forwarded-For` in its `Connection` would otherwise have the proxy
//! strip what the server behind it decides by.
//!
//! ```
//! use lunarlight_http::Headers;
//! use lunarlight_http::proxy::{self, Forwarding};
//! use lunarlight_ip::Range;
//!
//! let trusted = [Range::read("10.0.0.0/8").unwrap()];
//! let headers = Headers::received([("X-Forwarded-For", "6.6.6.6, 192.0.2.7, 10.0.0.2")]);
//! let peer = "10.0.0.1".parse().unwrap();
//! let client = proxy::client(peer, &headers, Forwarding::XForwardedFor, &trusted);
//! assert_eq!(client.address().to_string(), "192.0.2.7");
//!
//! let headers = Headers::received([
//!     ("Connection", "close, X-Secret"),
//!     ("X-Secret", "1"),
//!     ("Accept", "*/*"),
//! ]);
//! let kept = proxy::end_to_end(&headers);
//! let names: Vec<&str> = kept.iter().map(|(name, _)| name.as_str()).collect();
//! assert_eq!(names, ["Accept"]);
//! ```

use core::net::IpAddr;
use std::collections::BTreeSet;

/// The range of addresses a caller trusts proxies of, `lunarlight-ip`'s,
/// so that a caller names one without naming that crate.
pub use lunarlight_ip::Range;

use crate::Headers;
use crate::base::host_and_port;
use crate::field::{Reading, is_token};
use crate::host::HostName;

/// The headers that belong to one connection, in lower case, which a proxy
/// drops as it passes a message on, whether or not `Connection` lists them:
/// those RFC 9110 §7.6.1 names, `Proxy-Connection` that older clients still
/// send, the proxy's own credential and its challenge (§11.7), and
/// `Trailer`, whose fields a proxy that frames the body anew does not send.
pub const HOP_BY_HOP: [&str; 9] = [
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// The headers a proxy passes on whatever a `Connection` lists, in lower
/// case: those the server behind it decides by. A client may list any name
/// in its `Connection`, so a proxy that dropped each would strip, at the
/// client's word, what the server reads of who asks (`Authorization`,
/// `Cookie`), of who the client is (`Forwarded` and the `X-Forwarded-`
/// headers, `X-Real-IP`), or of what the message is (`Host` and the
/// `Content-` headers that frame and read its body). None of them belongs
/// to one connection, and [`HOP_BY_HOP`] names none of them.
pub const END_TO_END: [&str; 11] = [
    "authorization",
    "content-encoding",
    "content-length",
    "content-type",
    "cookie",
    "forwarded",
    "host",
    "x-forwarded-for",
    "x-forwarded-host",
    "x-forwarded-proto",
    "x-real-ip",
];

/// The header a caller's proxies name each client in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Forwarding {
    /// `Forwarded` (RFC 7239), whose elements name each client by its
    /// `for`, with the scheme (`proto`) and the `host` it asked for.
    Forwarded,
    /// `X-Forwarded-For`, a list of addresses, each with or without a port.
    XForwardedFor,
}

impl Forwarding {
    /// The header's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Forwarded => "Forwarded",
            Self::XForwardedFor => "X-Forwarded-For",
        }
    }
}

/// The client a request came from, as far as the proxies a caller trusts
/// tell it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    address: IpAddr,
    proto: Option<String>,
    host: Option<String>,
}

impl Client {
    /// The client's address, an IPv4-mapped one as the IPv4 address it
    /// maps.
    #[must_use]
    pub const fn address(&self) -> IpAddr {
        self.address
    }

    /// The scheme the client asked with, in lower case, where the proxy
    /// that names it said so in a `Forwarded` element.
    #[must_use]
    pub fn proto(&self) -> Option<&str> {
        self.proto.as_deref()
    }

    /// The `Host` the client asked for, as the proxy that names it wrote it
    /// in a `Forwarded` element.
    #[must_use]
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    /// The client at `address`, of whom nothing else is said.
    const fn at(address: IpAddr) -> Self {
        Self {
            address,
            proto: None,
            host: None,
        }
    }
}

/// The client of a request that connected from `peer` with `headers`, as
/// the proxies in `trusted` tell it in the header `forwarding` names.
///
/// Where `peer` is no proxy the caller trusts, it is the client, and
/// nothing a header says is read. Otherwise the header's list is read from
/// the right: each address that a trusted proxy names is the hop before
/// it, and the first that is not trusted is the client. Where the list
/// runs out, the leftmost address is the client. Where an entry cannot be
/// read, or names no address (`unknown`, an obfuscated node of RFC 7239
/// §6.3, or a `Forwarded` element with no `for`), the walk stops at the
/// last address it read: what is left of that entry may have been written
/// by anyone. Every header of the name, in the order received, is one list,
/// and an empty entry is passed over (RFC 9110 §5.6.1).
///
/// A `Forwarded` element is read as RFC 7239 §4 writes one: `;`-parted
/// pairs, each name a token, each value a token or a quoted string, no
/// name twice, a `for` of an IPv4 address or a bracketed IPv6 one with an
/// optional port, a `proto` that is a URI scheme and a `host` that is a
/// `Host`; an element that breaks any of it is one that cannot be read.
/// Nothing but `for`, `proto` and `host` is kept.
#[must_use]
pub fn client(
    peer: IpAddr,
    headers: &Headers,
    forwarding: Forwarding,
    trusted: &[Range],
) -> Client {
    let is_trusted = |address: IpAddr| trusted.iter().any(|range| range.contains(address));
    let mut client = Client::at(peer.to_canonical());
    if !is_trusted(client.address) {
        return client;
    }
    let mut hops = Vec::new();
    for value in headers.all(forwarding.name()) {
        let value = value.expose();
        match forwarding {
            Forwarding::Forwarded => forwarded(&value, &mut hops),
            Forwarding::XForwardedFor => hops.extend(
                value
                    .split(',')
                    .map(|entry| entry.trim_matches([' ', '\t']))
                    .filter(|entry| !entry.is_empty())
                    .map(|entry| listed(entry).map(Client::at)),
            ),
        }
    }
    for hop in hops.into_iter().rev() {
        let Some(hop) = hop else {
            break;
        };
        let onward = is_trusted(hop.address);
        client = hop;
        if !onward {
            break;
        }
    }
    client
}

/// `headers` without those of one connection: each that [`HOP_BY_HOP`]
/// names, and each that `Connection` lists but [`END_TO_END`] does not,
/// whatever the case of its name. A header that could not be written, and
/// so was not held, stays refused.
///
/// A proxy that writes headers of its own, such as `X-Forwarded-For`,
/// writes them after this, onto what it answers.
#[must_use]
pub fn end_to_end(headers: &Headers) -> Headers {
    let listed: Vec<String> = headers
        .all("connection")
        .flat_map(|value| {
            value
                .expose()
                .split(',')
                .map(|name| name.trim_matches([' ', '\t']).to_ascii_lowercase())
                .filter(|name| is_token(name))
                .collect::<Vec<_>>()
        })
        .collect();
    headers.without(|name| {
        HOP_BY_HOP.iter().any(|hop| name.eq_ignore_ascii_case(hop))
            || (listed
                .iter()
                .any(|listed| name.eq_ignore_ascii_case(listed))
                && !END_TO_END
                    .iter()
                    .any(|kept| name.eq_ignore_ascii_case(kept)))
    })
}

/// The hops of a `Forwarded` field, each a client or `None` where its
/// element cannot be read or names no address, appended to `hops`.
///
/// An element that cannot be read is passed over to the next comma outside
/// a quoted string, so the elements after it are read as they were written.
fn forwarded(field: &str, hops: &mut Vec<Option<Client>>) {
    let mut reading = Reading(field);
    loop {
        reading.space();
        if reading.done() {
            return;
        }
        if reading.eat(',') {
            continue;
        }
        let start = reading.0;
        let hop = element(&mut reading);
        reading.space();
        if hop.is_some() && (reading.done() || reading.0.starts_with(',')) {
            hops.push(hop);
        } else {
            hops.push(None);
            reading = Reading(past_element(start));
        }
    }
}

/// The client a `Forwarded` element names, where it can be read and names
/// an address.
fn element(reading: &mut Reading<'_>) -> Option<Client> {
    let mut named: BTreeSet<String> = BTreeSet::new();
    let mut node = None;
    let mut proto = None;
    let mut host = None;
    loop {
        // A pair may be empty: `;` follows `;`, or ends the element.
        if !(reading.done() || reading.0.starts_with([';', ',', ' ', '\t'])) {
            let name = reading.token()?.to_ascii_lowercase();
            if !reading.eat('=') {
                return None;
            }
            let value = if reading.eat('"') {
                reading.quoted()?
            } else {
                reading.token()?.to_owned()
            };
            if named.contains(&name) {
                return None;
            }
            match name.as_str() {
                "for" => node = Some(value),
                "proto" => proto = Some(scheme(&value)?),
                "host" => host = Some(authority(value)?),
                _ => {}
            }
            named.insert(name);
        }
        if !reading.eat(';') {
            break;
        }
    }
    Some(Client {
        address: self::node(&node?, true)?,
        proto,
        host,
    })
}

/// What is left of `rest` after the element it starts with: from the next
/// comma that is not in a quoted string, or nothing where none is.
fn past_element(rest: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    for (at, c) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ',' if !quoted => return rest.get(at..).unwrap_or_default(),
            _ => {}
        }
    }
    ""
}

/// The address an entry of `X-Forwarded-For` names: an address as it is
/// written, an IPv4 one with a port, or a bracketed IPv6 one with or
/// without a port.
fn listed(entry: &str) -> Option<IpAddr> {
    lunarlight_ip::read(entry)
        .ok()
        .map(|address| address.to_canonical())
        .or_else(|| node(entry, false))
}

/// The address a node names (RFC 7239 §6): an IPv4 address or a bracketed
/// IPv6 one, and a port after a `:` where there is one, an obfuscated one
/// (`_` and letters, digits, `.`, `_` and `-`) only where `obfuscated`
/// says. `unknown` and an obfuscated name name none.
fn node(text: &str, obfuscated: bool) -> Option<IpAddr> {
    let (address, after) = if let Some(rest) = text.strip_prefix('[') {
        let (address, after) = rest.split_once(']')?;
        let address = lunarlight_ip::read(address).ok().filter(IpAddr::is_ipv6)?;
        (address, after)
    } else {
        let end = text.find(':').unwrap_or(text.len());
        let (address, after) = text.split_at_checked(end)?;
        let address = lunarlight_ip::read(address).ok().filter(IpAddr::is_ipv4)?;
        (address, after)
    };
    let ported = match after.strip_prefix(':') {
        None => after.is_empty(),
        Some(port) => match port.strip_prefix('_') {
            Some(hidden) => {
                obfuscated
                    && !hidden.is_empty()
                    && hidden
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
            }
            None => (1..=5).contains(&port.len()) && port.bytes().all(|byte| byte.is_ascii_digit()),
        },
    };
    ported.then_some(address.to_canonical())
}

/// `text` as a URI scheme (RFC 3986 §3.1), in lower case.
fn scheme(text: &str) -> Option<String> {
    let mut bytes = text.bytes();
    let first = bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic());
    (first && bytes.all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte)))
        .then(|| text.to_ascii_lowercase())
}

/// `text` where it is a `Host`: a host name, an IPv4 address or a
/// bracketed IPv6 one, and a port where there is one.
fn authority(text: String) -> Option<String> {
    let (host, _) = host_and_port(&text).ok()?;
    let read = match host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
    {
        Some(address) => lunarlight_ip::read(address).is_ok_and(|address| address.is_ipv6()),
        None => lunarlight_ip::read(host).is_ok() || HostName::new(host).is_ok(),
    };
    read.then_some(text)
}

#[cfg(test)]
mod tests;
