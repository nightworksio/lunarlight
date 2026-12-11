//! Where a WebSocket's URL leads, read once for every adapter.
//!
//! An adapter over bytes dials the host and port and writes the path; one
//! on a host that upgrades a request itself asks for the web URL; a policy
//! judges that web URL. Each reading its own way would open a socket to
//! one place and judge another, so each takes the URL from here.

use std::fmt;

use lunarlight_secret::{Secret, SecretText, Segment};
use zeroize::Zeroizing;

/// The schemes a WebSocket's URL is read with, each beside the web scheme
/// whose host and port rules it shares.
const AS_WEB: &[(&str, &str)] = &[("ws", "http"), ("wss", "https")];

/// The same, back.
const AS_SOCKET: &[(&str, &str)] = &[("http", "ws"), ("https", "wss")];

/// Where a WebSocket's URL leads, as RFC 6455 §3 writes one: whether it is
/// secured, its host and port as a [`Dial`](crate::Dial) takes them, the
/// authority as the `Host` header writes it, and the path and query asked
/// for.
///
/// The path and query may hold a ticket to connect with, so they are held
/// where they are wiped, and `Debug` shows where it leads alone.
#[derive(Clone, PartialEq, Eq)]
pub struct Place {
    secured: bool,
    host: String,
    port: u16,
    authority: String,
    target: Zeroizing<String>,
}

impl Place {
    /// `url` read as a WebSocket's, without a copy of its path and query
    /// that is not wiped.
    ///
    /// The scheme is `ws` or `wss`, in any case, and `//` follows it. The
    /// authority ends at the first `/`, `?` or `#`, and holds no user: a
    /// credential goes in a header, and readers of a URL disagree about
    /// where a user ends. It names a host, an IPv6 one in brackets; whether
    /// that is a name or an address is the dial's to read. A port, where
    /// there is one, is decimal digits and no more than 65535. The path and
    /// query are sent as written, so they are visible ASCII alone; a
    /// fragment is never sent.
    pub(crate) fn read(url: &str) -> Result<Self, NotASocket> {
        let scheme = |name: &str| {
            url.get(..name.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(name))
        };
        let (secured, rest) = if scheme("wss://") {
            (true, url.get(6..).unwrap_or_default())
        } else if scheme("ws://") {
            (false, url.get(5..).unwrap_or_default())
        } else {
            return Err(NotASocket::Scheme);
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, after) = rest.split_at(end);
        if authority.contains('@') {
            return Err(NotASocket::User);
        }
        let (host, port) = match authority.strip_prefix('[') {
            Some(bracketed) => {
                let (host, after) = bracketed.split_once(']').ok_or(NotASocket::Host)?;
                match after {
                    "" => (host, None),
                    _ => (host, Some(after.strip_prefix(':').ok_or(NotASocket::Port)?)),
                }
            }
            None => match authority.rsplit_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            },
        };
        if host.is_empty() {
            return Err(NotASocket::Host);
        }
        let port = match port {
            None if secured => 443,
            None => 80,
            Some(digits) if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) => {
                digits.parse().map_err(|_| NotASocket::Port)?
            }
            Some(_) => return Err(NotASocket::Port),
        };
        let asked = after.split('#').next().unwrap_or_default();
        let mut target = Zeroizing::new(String::with_capacity(asked.len().saturating_add(1)));
        if !asked.starts_with('/') {
            target.push('/');
        }
        target.push_str(asked);
        if !target.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(NotASocket::Target);
        }
        Ok(Self {
            secured,
            host: host.to_owned(),
            port,
            authority: authority.to_owned(),
            target,
        })
    }

    /// Whether the socket is secured with TLS from its first byte: whether
    /// its URL is a `wss:` one.
    #[must_use]
    pub const fn secured(&self) -> bool {
        self.secured
    }

    /// The host, as a dial takes it: an IPv6 address without its brackets.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The port: the URL's, or 443 for `wss:` and 80 for `ws:`.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// The host and the port as the URL writes them, which is what the
    /// `Host` header carries.
    #[must_use]
    pub fn authority(&self) -> &str {
        &self.authority
    }

    /// The path and the query asked for, from the `/` that begins them,
    /// without the fragment, which is never sent.
    #[must_use]
    pub fn target(&self) -> &str {
        &self.target
    }
}

/// Where it leads, and nothing of the path and query, which may hold a
/// ticket.
impl fmt::Debug for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Place")
            .field("secured", &self.secured)
            .field("host", &self.host)
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

/// `url` with its scheme replaced as `schemes` pair them, any case of it
/// matched, or nothing where it has none of them.
///
/// The scheme is in the first part of the text. Where that part is a
/// secret, the part with its scheme replaced is one too, and its value is
/// written once, into the secret that holds it.
fn rescheme(url: &SecretText, schemes: &[(&str, &str)]) -> Option<SecretText> {
    let (first, rest) = url.segments().split_first()?;
    let replaced = |text: &str| {
        let (scheme, after) = text.split_once(':')?;
        let (_, to) = schemes
            .iter()
            .find(|(from, _)| scheme.eq_ignore_ascii_case(from))?;
        Some(format!("{to}:{after}"))
    };
    let mut rewritten = match first {
        Segment::Plain(text) => SecretText::plain(replaced(text)?),
        Segment::Secret(secret) => SecretText::secret(Secret::new(replaced(secret.expose())?)),
    };
    for segment in rest {
        rewritten = match segment {
            Segment::Plain(text) => rewritten.then(text.as_str()),
            Segment::Secret(secret) => rewritten.then_secret(secret.clone()),
        };
    }
    Some(rewritten)
}

/// `url`, a WebSocket's, as the web URL it shares a host and a port with:
/// `ws` as `http` and `wss` as `https`, its secrets where they were.
pub(crate) fn web(url: &SecretText) -> Option<SecretText> {
    rescheme(url, AS_WEB)
}

/// `url`, a web URL, as the WebSocket URL it shares a host and a port with:
/// `http` as `ws` and `https` as `wss`, its secrets where they were.
pub(crate) fn socket(url: &SecretText) -> Option<SecretText> {
    rescheme(url, AS_SOCKET)
}

/// Why a URL is no WebSocket's that a socket can be opened to.
///
/// It says what is wrong and never what the URL says: a URL may carry a
/// ticket, or a user and a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NotASocket {
    /// Its scheme is neither `ws` nor `wss`, or `//` does not follow it.
    Scheme,
    /// It names a user. A credential goes in a header.
    User,
    /// It has no host, or its host's brackets are not closed.
    Host,
    /// Its port is not decimal digits, or is past 65535.
    Port,
    /// Its path or query holds what cannot be sent as it is written: a
    /// space, a control character or a character that is not ASCII.
    Target,
}

impl NotASocket {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Scheme => "scheme",
            Self::User => "user",
            Self::Host => "host",
            Self::Port => "port",
            Self::Target => "target",
        }
    }
}

impl fmt::Display for NotASocket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Scheme => "it is no ws: or wss: URL",
            Self::User => "it names a user, and a credential goes in a header",
            Self::Host => "its host cannot be read",
            Self::Port => "its port cannot be read",
            Self::Target => "its path or query cannot be sent as it is written",
        })
    }
}

impl std::error::Error for NotASocket {}

#[cfg(test)]
mod tests;
