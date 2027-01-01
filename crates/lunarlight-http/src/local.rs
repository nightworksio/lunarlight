//! A guard for an API that listens on this machine, against a page that
//! rebinds a name to it.
//!
//! An API on loopback is reachable from any page its user happens to visit.
//! Such a page cannot read a response from another origin, but it can send
//! a request the API acts on, and a check of the `Origin` alone is
//! defeated by DNS rebinding: the page's own name is made to resolve to
//! `127.0.0.1`, so its requests reach the API as requests to the page's
//! own origin, carrying that name in their `Host`. What a rebinding needs
//! is a name, as a name is what it rebinds, so a request is held to the
//! names the API answers to: its `Host`, and its `Origin` where it has
//! one, each at the port the API listens on.
//!
//! [`Listening`] says where the API listens. On this machine alone it
//! answers to loopback's names, `localhost` and any name under it (RFC 6761
//! §6.3, which a browser resolves to loopback whatever a resolver says),
//! and to any loopback address; offered past this machine, to any address
//! written as one too, which cannot be made to resolve anywhere. Each name
//! the caller gives besides is answered to on either, such as the one name
//! a paired device reaches it by: a name somebody else's page is served
//! under is the one a rebound request carries, so a caller names only its
//! own.
//!
//! [`Listening::strictly`] takes less: of the loopback addresses
//! `127.0.0.1` and `[::1]` alone, as they are written, and the names as
//! ever, each with its port. It is for an API whose clients were handed the
//! address whole, to which any other spelling is a stranger's.
//!
//! A browser sends no `Origin` with a `GET` it navigates to or loads an
//! image by, so a page of another site reaches the API through those.
//! Such a request carries `Sec-Fetch-Site` (Fetch Metadata), and one that
//! says `cross-site` is refused. A request with neither header is let
//! through, as a script and a command-line client are entitled to say
//! nothing of where they are; it is the browser this exists to catch, and
//! a browser that names neither is one too old to send either.
//!
//! [`Listening::admits`] asks for both. Each is asked on its own by
//! [`Listening::admits_host`] and [`Listening::admits_origin`], for a
//! caller to whom the other is somebody else's to hold.
//!
//! [`stays_here`] is the question the other way round, of a client: whether
//! a request to a URL is to this machine itself, which no network carries.
//!
//! This is one of two things a local API stands behind: a secret the
//! caller carries, which a page cannot read and so cannot send, is the
//! other, and is the caller's own.
//!
//! ```
//! use lunarlight_http::local::Listening;
//! use lunarlight_http::{Headers, HostName};
//!
//! let listening = Listening::here(8080).named(HostName::new("box.home.example").unwrap());
//! let local = Headers::received([("Host", "localhost:8080"), ("Origin", "http://localhost:8080")]);
//! assert!(listening.admits(&local).is_ok());
//! let rebound = Headers::received([("Host", "attacker.example:8080")]);
//! assert_eq!(listening.admits(&rebound).unwrap_err().kind(), "host");
//! ```

use core::fmt;
use core::net::IpAddr;

use crate::Headers;
use crate::base::{agreed, host_and_port};
use crate::host::{HostName, unrooted};

/// The port a `Host` or an `Origin` with none names over plain HTTP.
const HTTP_PORT: u16 = 80;

/// The port a `Host` or an `Origin` with none names over HTTPS.
const HTTPS_PORT: u16 = 443;

/// The addresses a strict API answers to, as they are written.
const STRICT: [&str; 2] = ["127.0.0.1", "[::1]"];

/// The name every loopback address answers to, and every name under it.
const LOCALHOST: &str = "localhost";

/// Where a local API listens: the port, whether it is served over TLS,
/// whether it is offered past this machine, the names it answers to
/// besides loopback's, and how strictly it reads an address and its port.
///
/// The port rather than an address, as an API offered to a network takes
/// an address on each family it can, and a request names whichever one the
/// device it is on reached: the port is what every one of them shares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listening {
    port: u16,
    encrypted: bool,
    beyond: bool,
    strict: bool,
    names: Vec<HostName>,
}

impl Listening {
    /// Listening on this machine and nowhere else, at `port`, over plain
    /// HTTP.
    #[must_use]
    pub const fn here(port: u16) -> Self {
        Self {
            port,
            encrypted: false,
            beyond: false,
            strict: false,
            names: Vec::new(),
        }
    }

    /// Served over TLS, so that a `Host` naming no port names 443.
    #[must_use]
    pub fn encrypted(mut self) -> Self {
        self.encrypted = true;
        self
    }

    /// Offered past this machine, so that a host written as an address
    /// answers too: the addresses a machine answers on change with its
    /// network, and none can be rebound, as an address is no name.
    #[must_use]
    pub fn beyond(mut self) -> Self {
        self.beyond = true;
        self
    }

    /// Answering to `127.0.0.1` and `[::1]` alone of the loopback addresses,
    /// each as it is written here: not to another of them, nor to another
    /// spelling of these two. And a `Host` or an `Origin` that names no port
    /// is refused, whatever its scheme's is.
    ///
    /// `localhost` and a name under it answer still, with the port, as
    /// people type them: both stay on this machine (RFC 6761 §6.3). A name
    /// that only resolves to loopback is refused, as it always is.
    ///
    /// A browser leaves the port out where it is its scheme's, 80 or 443, so
    /// one reaches an API held strictly at another port alone. What the
    /// caller adds by name, with [`beyond`](Self::beyond) or
    /// [`named`](Self::named), answers still, with its port.
    #[must_use]
    pub fn strictly(mut self) -> Self {
        self.strict = true;
        self
    }

    /// Answering to `name` too, compared without regard to case or the
    /// dot of the root.
    #[must_use]
    pub fn named(mut self, name: HostName) -> Self {
        self.names.push(name);
        self
    }

    /// The port it listens on.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// Whether it is served over TLS.
    #[must_use]
    pub const fn is_encrypted(&self) -> bool {
        self.encrypted
    }

    /// Whether a request with `headers` says it came to where this
    /// listens: one `Host`, naming a name it answers to at its port, and at
    /// most one `Origin`, `http` or `https` and nothing but the scheme and
    /// the authority, naming the same. A `Host` with no port names the
    /// port of the scheme this is served over, and an `Origin` with none
    /// the port of its own scheme. `Origin: null`, which a sandboxed page
    /// or a redirect sends, names nowhere and is refused.
    ///
    /// # Errors
    ///
    /// [`NotHere`] of the kind `host` where the `Host` is missing, sent
    /// twice or names elsewhere, and `origin` where the `Origin` is sent
    /// twice, cannot be read or names elsewhere. The `Host` is read first.
    pub fn admits(&self, headers: &Headers) -> Result<(), NotHere> {
        self.admits_host(headers)?;
        self.admits_origin(headers)
    }

    /// Whether the one `Host` of `headers` names a name this answers to at
    /// its port, whatever the `Origin` says: for a service that lets pages
    /// of other origins ask it, as its own CORS says, and has still to
    /// refuse a name rebound to it.
    ///
    /// # Errors
    ///
    /// [`NotHere`] of the kind `host` where the `Host` is missing, sent
    /// twice or names elsewhere.
    pub fn admits_host(&self, headers: &Headers) -> Result<(), NotHere> {
        let mut hosts = headers.all("host");
        let host = hosts.next().ok_or(NotHere(NotHereKind::Host))?;
        let default = if self.encrypted {
            HTTPS_PORT
        } else {
            HTTP_PORT
        };
        if hosts.next().is_some() || !self.answers(&host.expose(), default) {
            return Err(NotHere(NotHereKind::Host));
        }
        Ok(())
    }

    /// Whether the `Origin` of `headers`, where it has one, names an origin
    /// this listens at, whatever the `Host` says: for a server behind a
    /// proxy that writes the `Host` itself. On its own it stops no name
    /// rebound to this machine, whose pages name themselves in both, so
    /// what stands before the server has to hold the `Host`.
    ///
    /// A request with no `Origin` is held to its `Sec-Fetch-Site`, where it
    /// has one: a browser that sends it for a navigation or an image of a
    /// page of another site says `cross-site`. A request with neither is
    /// let through.
    ///
    /// # Errors
    ///
    /// [`NotHere`] of the kind `origin` where the `Origin` is sent twice,
    /// cannot be read or names elsewhere, or where there is none and a
    /// `Sec-Fetch-Site` says `cross-site`.
    pub fn admits_origin(&self, headers: &Headers) -> Result<(), NotHere> {
        let mut origins = headers.all("origin");
        let Some(origin) = origins.next() else {
            if headers
                .all("sec-fetch-site")
                .any(|site| is_cross_site(&site.expose()))
            {
                return Err(NotHere(NotHereKind::Origin));
            }
            return Ok(());
        };
        if origins.next().is_some() || !self.answers_origin(&origin.expose()) {
            return Err(NotHere(NotHereKind::Origin));
        }
        Ok(())
    }

    /// Whether `origin` is an origin this answers at: `http://` or
    /// `https://`, in any case, and an authority with nothing after it.
    fn answers_origin(&self, origin: &str) -> bool {
        let Some((scheme, authority)) = origin.split_once("://") else {
            return false;
        };
        let default = if scheme.eq_ignore_ascii_case("https") {
            HTTPS_PORT
        } else if scheme.eq_ignore_ascii_case("http") {
            HTTP_PORT
        } else {
            return false;
        };
        !authority.contains(['/', '?', '#', '@']) && self.answers(authority, default)
    }

    /// Whether `authority` names a host this answers to, at its port, a
    /// missing port being `default`, or refused where this is strict.
    fn answers(&self, authority: &str, default: u16) -> bool {
        let Ok((host, port)) = host_and_port(authority) else {
            return false;
        };
        let port = port.or_else(|| (!self.strict).then_some(default));
        if port != Some(self.port) {
            return false;
        }
        match Named::read(host) {
            Some(Named::Address(_)) if self.beyond => true,
            Some(Named::Address(_)) if self.strict => STRICT.contains(&host),
            Some(Named::Address(address)) => is_loopback(address),
            Some(Named::Name(name)) => is_localhost(&name) || self.names.contains(&name),
            None => false,
        }
    }
}

/// What the host of an authority is.
enum Named {
    Address(IpAddr),
    Name(HostName),
}

impl Named {
    /// `host` as an address, one of IPv6 in brackets and one of IPv4 in
    /// none, or as a name, where it is either.
    fn read(host: &str) -> Option<Self> {
        let bracketed = host
            .strip_prefix('[')
            .and_then(|inside| inside.strip_suffix(']'));
        if let Some(inside) = bracketed {
            let address = lunarlight_ip::read(inside).ok();
            return address.filter(IpAddr::is_ipv6).map(Self::Address);
        }
        let address = lunarlight_ip::read(host).ok().map(Self::Address);
        address.or_else(|| HostName::new(host).ok().map(Self::Name))
    }
}

/// Whether a request to `url` is to this machine itself: an `http` or
/// `https` URL whose host is `localhost` or a name under it, or a loopback
/// address, whatever its port. No network carries such a request, so it is
/// sent where there is none.
///
/// It is told by the host as it is written, so a name that a resolver leads
/// to loopback is not. A URL whose host two readers could read as two is
/// not either, as [`origin_of`](crate::base::origin_of) gives it no origin.
///
/// ```
/// use lunarlight_http::local::stays_here;
///
/// assert!(stays_here("http://localhost:4100/api/notes"));
/// assert!(stays_here("http://[::1]:4100"));
/// assert!(!stays_here("https://notes.example/"));
/// assert!(!stays_here("http://192.168.1.20:4100/"));
/// ```
#[must_use]
pub fn stays_here(url: &str) -> bool {
    match agreed(url).and_then(|(_, host, _)| Named::read(host)) {
        Some(Named::Address(address)) => is_loopback(address),
        Some(Named::Name(name)) => is_localhost(&name),
        None => false,
    }
}

/// Whether a `Sec-Fetch-Site` says `cross-site`, in any case, or lists it
/// among what it says: a field sent twice is one list, and a request that
/// says it came from another site anywhere in it is held to that.
fn is_cross_site(site: &str) -> bool {
    site.split(',').any(|said| {
        said.trim_matches([' ', '\t'])
            .eq_ignore_ascii_case("cross-site")
    })
}

/// Whether `name` is `localhost` or a name under it.
fn is_localhost(name: &HostName) -> bool {
    let written = unrooted(name.as_str());
    written
        .len()
        .checked_sub(LOCALHOST.len())
        .and_then(|at| written.get(at..).zip(written.get(..at)))
        .is_some_and(|(last, before)| {
            last.eq_ignore_ascii_case(LOCALHOST) && (before.is_empty() || before.ends_with('.'))
        })
}

/// Whether `address` is a loopback one, an IPv4-mapped one as the IPv4
/// address it maps.
fn is_loopback(address: IpAddr) -> bool {
    address.to_canonical().is_loopback()
}

/// What of a request named somewhere other than where a local API
/// listens, by its name in every language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NotHereKind {
    /// The `Host` is missing, sent twice or names elsewhere.
    Host,
    /// The `Origin` is sent twice, cannot be read or names elsewhere, or
    /// there is none and `Sec-Fetch-Site` says `cross-site`.
    Origin,
}

impl NotHereKind {
    /// The kind's name, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::Origin => "origin",
        }
    }
}

impl fmt::Display for NotHereKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Host => "the request's Host names no host this listens as, at its port",
            Self::Origin => {
                "the request's Origin, or its Sec-Fetch-Site, names no origin this listens at"
            }
        })
    }
}

/// Why a request was refused by a local API's guard. It holds no header:
/// the name a rebound request carries is the attacker's, and is no one's to
/// print.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NotHere(NotHereKind);

impl NotHere {
    /// What named elsewhere.
    #[must_use]
    pub const fn reason(&self) -> NotHereKind {
        self.0
    }

    /// The kind's name, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.0.name()
    }
}

impl fmt::Display for NotHere {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for NotHere {}

#[cfg(test)]
mod tests;
