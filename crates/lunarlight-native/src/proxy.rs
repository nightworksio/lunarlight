//! The proxies a policy reaches hosts through, read once for every native
//! adapter.
//!
//! Each adapter that read the environment for itself would read it a
//! little differently: one would take `HTTP_PROXY` and another not, one
//! would match `NO_PROXY`'s addresses and another its names alone. A host
//! one adapter reaches through the proxy and another directly is a host a
//! network's owner cannot reason about, so the reading is here.
//!
//! A proxy is an `http` or an `https` URL. Who asks, a user and a password
//! in it, is a secret, written as HTTP Basic once and sent to a proxy
//! reached over TLS alone: one reached in the clear whose URL carries a
//! user is refused, as no policy allows a secret in the clear.
//!
//! From the environment, a connection that carries `http:` or `ws:` goes
//! through `HTTP_PROXY`'s proxy, and any other through `HTTPS_PROXY`'s,
//! each in either case and each falling back on `ALL_PROXY`'s; an empty
//! value names none. Where `REQUEST_METHOD` is set this runs as a CGI
//! program, whose environment holds each header of the request it serves
//! as `HTTP_` and its name, so `HTTP_PROXY` there is what a request's
//! `Proxy` header said and is not read; `http_proxy` is. `NO_PROXY`, or
//! `no_proxy`, lists the hosts reached directly, separated by commas: `*`
//! for every host; a name, with a leading `.` or `*.` or none, for it and
//! every name beneath it; an address, or a range of them in CIDR notation,
//! for a host written as one of them; and any but `*` followed by `:` and a
//! port, for that port alone. Case and one trailing dot do not count, and
//! an entry that is none of these matches nothing.

use std::fmt;

use lunarlight_egress::{Policy, Proxy};
use lunarlight_http::{Authorization, percent};
use lunarlight_ip::Range;
use lunarlight_secret::{Secret, SecretText};
use zeroize::Zeroizing;

use crate::error::BuildError;

/// What a connection carries, which says the proxy it goes through, as the
/// environment's variables are named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carrying {
    /// A request to an `http:` URL, or a WebSocket to a `ws:` one.
    Http,
    /// A request to an `https:` URL, a WebSocket to a `wss:` one, or a
    /// stream of any other protocol, which a proxy tunnels as it tunnels
    /// TLS.
    Https,
}

/// The proxies a policy reaches hosts through, and the hosts it reaches
/// directly.
#[derive(Clone, Default)]
pub struct Proxies {
    http: Option<Proxied>,
    https: Option<Proxied>,
    bypassed: Vec<Entry>,
}

impl Proxies {
    /// The proxies `policy` names: none, the one at its URL for every
    /// connection, or the environment's, where it says so and pins no
    /// certificate. `environment` answers a variable's value, so the
    /// environment is read where the adapter is built and nowhere else.
    ///
    /// # Errors
    ///
    /// [`BuildError::Proxy`] where a proxy's URL cannot be read, is not an
    /// `http` or `https` one, carries a user over `http`, or carries a user
    /// HTTP Basic cannot write.
    pub fn of(
        policy: &Policy,
        environment: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, BuildError> {
        match policy.through() {
            Proxy::Direct => Ok(Self::default()),
            Proxy::At(url) => {
                let proxied = read(url)?;
                Ok(Self {
                    http: Some(proxied.clone()),
                    https: Some(proxied),
                    bypassed: Vec::new(),
                })
            }
            Proxy::Environment => {
                let named = |names: &[&str]| {
                    names
                        .iter()
                        .find_map(|name| environment(name).filter(|value| !value.is_empty()))
                };
                let all = named(&["ALL_PROXY", "all_proxy"]);
                let http: &[&str] = if environment("REQUEST_METHOD").is_some() {
                    &["http_proxy"]
                } else {
                    &["HTTP_PROXY", "http_proxy"]
                };
                let http = named(http).or_else(|| all.clone());
                let https = named(&["HTTPS_PROXY", "https_proxy"]).or(all);
                let proxied = |url: String| read(&SecretText::secret(Secret::new(url)));
                let bypassed = ["NO_PROXY", "no_proxy"]
                    .into_iter()
                    .find_map(&environment)
                    .map(|list| entries(&list))
                    .unwrap_or_default();
                Ok(Self {
                    http: http.map(proxied).transpose()?,
                    https: https.map(proxied).transpose()?,
                    bypassed,
                })
            }
        }
    }

    /// Whether there is no proxy at all.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.http.is_none() && self.https.is_none()
    }

    /// Every proxy, each once where both kinds of connection go through the
    /// same URL.
    pub fn each(&self) -> impl Iterator<Item = &Proxied> {
        let https = self
            .https
            .as_ref()
            .filter(|https| self.http.as_ref().is_none_or(|http| http.url != https.url));
        self.http.iter().chain(https)
    }

    /// The proxy a connection that carries `carrying` to `host` on `port`
    /// goes through, or none where it reaches the host directly. `host` is
    /// a name, or an address with or without its brackets.
    #[must_use]
    pub fn through(&self, carrying: Carrying, host: &str, port: u16) -> Option<&Proxied> {
        let proxied = match carrying {
            Carrying::Http => self.http.as_ref(),
            Carrying::Https => self.https.as_ref(),
        };
        proxied.filter(|_| !self.bypasses(host, port))
    }

    /// Whether `host` on `port` is reached directly, as `NO_PROXY` says.
    fn bypasses(&self, host: &str, port: u16) -> bool {
        let host = host
            .strip_prefix('[')
            .and_then(|inner| inner.strip_suffix(']'))
            .unwrap_or(host);
        let address = lunarlight_ip::read(host).ok();
        let name = unqualified(host).to_ascii_lowercase();
        self.bypassed.iter().any(|entry| match entry {
            Entry::Every => true,
            Entry::Address { range, at } => {
                at.is_none_or(|at| at == port) && address.is_some_and(|ip| range.contains(ip))
            }
            Entry::Name { listed, at } => {
                at.is_none_or(|at| at == port)
                    && address.is_none()
                    && (name == *listed
                        || name
                            .strip_suffix(listed.as_str())
                            .is_some_and(|before| before.ends_with('.')))
            }
        })
    }
}

/// The proxies, and nothing of who asks them.
impl fmt::Debug for Proxies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Proxies")
            .field("http", &self.http)
            .field("https", &self.https)
            .field("bypassed", &self.bypassed.len())
            .finish()
    }
}

/// One proxy: where it is, whether it is reached over TLS, and what it is
/// told of who asks.
#[derive(Clone)]
pub struct Proxied {
    url: SecretText,
    host: String,
    port: u16,
    secured: bool,
    authorization: Option<SecretText>,
}

impl Proxied {
    /// Its URL, as it was given, a user and a password in it: for a client
    /// that reads a proxy's URL itself.
    #[must_use]
    pub const fn url(&self) -> &SecretText {
        &self.url
    }

    /// Its host, an IPv6 address without its brackets.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Its port: the URL's, or 443 for `https` and 80 for `http`.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// Whether it is reached over TLS: whether its URL is an `https` one.
    #[must_use]
    pub const fn secured(&self) -> bool {
        self.secured
    }

    /// Who asks, as a `Proxy-Authorization` value of HTTP Basic, where its
    /// URL carries a user. It is sent once TLS with the proxy is up, and
    /// only a proxy reached over TLS has one.
    #[must_use]
    pub const fn authorization(&self) -> Option<&SecretText> {
        self.authorization.as_ref()
    }
}

/// Where it is and how it is reached, and nothing of who asks.
impl fmt::Debug for Proxied {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Proxied")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("secured", &self.secured)
            .finish_non_exhaustive()
    }
}

/// The proxy at `url`, which may hold a user and a password.
fn read(url: &SecretText) -> Result<Proxied, BuildError> {
    let unusable = |reason: &str| BuildError::Proxy {
        reason: reason.to_owned(),
    };
    let parsed = url::Url::parse(&url.expose()).map_err(|_| unusable("its URL cannot be read"))?;
    let secured = match parsed.scheme() {
        "http" => false,
        "https" => true,
        _ => {
            return Err(unusable(
                "a tunnel is asked of an http or https proxy alone",
            ));
        }
    };
    // An http or https URL always names a host: the reader refuses one
    // without.
    let host = parsed.host_str().unwrap_or_default();
    let host = host
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(host)
        .to_owned();
    let authorization = match parsed.username() {
        "" => None,
        _ if !secured => {
            return Err(unusable(
                "its user would be sent in the clear, so it is reached over https or told no user",
            ));
        }
        user => {
            let user = percent_decoded(user);
            let password = Secret::new(percent_decoded(parsed.password().unwrap_or_default()));
            let header = Authorization::basic_header(&user, &password);
            Some(header.ok_or_else(|| unusable("its user cannot be sent"))?)
        }
    };
    Ok(Proxied {
        url: url.clone(),
        host,
        port: parsed.port().unwrap_or(if secured { 443 } else { 80 }),
        secured,
        authorization,
    })
}

/// `text` with its percent-escapes read, as a URL writes a user and a
/// password. What it was read into is wiped.
fn percent_decoded(text: &str) -> String {
    let bytes = Zeroizing::new(percent::decode(text));
    String::from_utf8_lossy(&bytes).into_owned()
}

/// An entry of `NO_PROXY`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    /// `*`: every host.
    Every,
    /// An address or a range, matched against a host written as an
    /// address, on any port or on `at` alone.
    Address { range: Range, at: Option<u16> },
    /// A name, in lower case and without its leading `.` or `*.` or its
    /// trailing dot, matched against it and every name beneath it, on any
    /// port or on `at` alone.
    Name { listed: String, at: Option<u16> },
}

/// The entries of the `NO_PROXY` list `list`, each that can be read.
fn entries(list: &str) -> Vec<Entry> {
    list.split(',').filter_map(entry).collect()
}

/// `text` as an entry of `NO_PROXY`, or nothing where it is empty or can
/// be read as none.
fn entry(text: &str) -> Option<Entry> {
    let text = text.trim();
    if text == "*" {
        return Some(Entry::Every);
    }
    let (host, at) = ported(text)?;
    if let Some((address, prefix)) = host.split_once('/') {
        // A range is read as the addresses it covers, a bit set past its
        // prefix masked away, as the clients that read this list read it.
        let address = lunarlight_ip::read(address).ok()?;
        let range = Range::around(address, prefix.parse().ok()?).ok()?;
        return Some(Entry::Address { range, at });
    }
    if let Ok(range) = Range::read(host) {
        return Some(Entry::Address { range, at });
    }
    let name = host.strip_prefix("*.").unwrap_or(host);
    let name = unqualified(name.strip_prefix('.').unwrap_or(name));
    (!name.is_empty()).then(|| Entry::Name {
        listed: name.to_ascii_lowercase(),
        at,
    })
}

/// `text` as a host and the port it is written with, an IPv6 address in
/// brackets where there is one; nothing where the port cannot be read.
fn ported(text: &str) -> Option<(&str, Option<u16>)> {
    if let Some((inner, after)) = text
        .strip_prefix('[')
        .and_then(|bracketed| bracketed.split_once(']'))
    {
        return match after.strip_prefix(':') {
            None if after.is_empty() => Some((inner, None)),
            None => None,
            Some(digits) => Some((inner, Some(port(digits)?))),
        };
    }
    match text.rsplit_once(':') {
        // Two colons or more are an IPv6 address, written without
        // brackets and so without a port.
        Some((host, digits)) if !host.contains(':') => Some((host, Some(port(digits)?))),
        _ => Some((text, None)),
    }
}

/// `digits` as a port: decimal digits, no more than 65535.
fn port(digits: &str) -> Option<u16> {
    let decimal = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    decimal.then(|| digits.parse().ok()).flatten()
}

/// `host` without the one trailing dot that makes a name fully qualified.
fn unqualified(host: &str) -> &str {
    host.strip_suffix('.').unwrap_or(host)
}

#[cfg(test)]
mod tests;
