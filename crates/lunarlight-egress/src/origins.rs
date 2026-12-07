//! The other origins one request may be redirected to.
//!
//! A policy follows redirects for every request or for none, and to any host
//! its list lets through. Some requests are known to be redirected, and to
//! where: a registry hands a download to a storage service, an API sends a
//! report to the host that renders it. Widening the policy for those would
//! widen it for every request. [`Origins`] names, for the requests sent with
//! them, the origins beside their own that a redirect may lead to, and how
//! many redirects they follow. A redirect anywhere else is the answer.
//!
//! An origin's host is held to the rule a list of [`Hosts`](crate::Hosts)
//! holds its hosts to: a host name as DNS writes it, with a name in another
//! script written as its A-labels (`xn--bcher-kva.example`), or an address
//! written as an address is (`https://127.0.0.1`, not `https://127.1`).
//! An entry a URL parser would also take, such as `https://bücher.example`
//! or `https://a_b.example`, is refused rather than read into an origin its
//! owner did not write.
//!
//! An origin is matched as a browser matches one: scheme, host and port,
//! each as the URL parser settles them. Case does not count, a name in
//! another script is its ASCII (punycode) form, and a scheme's own port is
//! the same as none. Nothing else is loosened: `https://cdn.example` does
//! not let `http://cdn.example`, `https://cdn.example:8443` or
//! `https://eu.cdn.example` through, and a name with a trailing dot is
//! another origin, as it is to a browser.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_secret::SecretText;
use url::Url;

use crate::list::{self, EntryFault, Misread, Refused};

/// The origins, beside its own, that a request sent with them may be
/// redirected to, and the most redirects it follows.
///
/// A request sent through [`Egress::following`](crate::Egress::following)
/// follows a redirect to its own origin or to one of these, and takes the
/// redirect as its answer where it leads anywhere else. Every other rule of
/// the policy holds on each hop: only a `GET` or a `HEAD` without a body is
/// followed, never from HTTPS to anything less, each host is checked as the
/// first one was, it has to be on the policy's [`Hosts`](crate::Hosts) where
/// there are any, and another origin is sent no credential. A pinned policy follows
/// nothing.
///
/// An empty list follows redirects within the request's own origin alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origins {
    listed: BTreeSet<String>,
    most: u8,
}

impl Origins {
    /// The origins `listed`, each a scheme and a host with any port, as a
    /// URL begins: `https://cdn.example`, `https://cdn.example:8443/`. A
    /// request sent with them follows at most one redirect, unless
    /// [`redirects`](Self::redirects) says otherwise.
    ///
    /// # Errors
    ///
    /// Where an entry is not an origin on its own: it is not an `http` or
    /// `https` URL with a host, carries a user, a path, a query or a
    /// fragment, or its host is neither a host name as DNS writes it nor an
    /// address written as one is. Refused here so that a mistyped entry cannot sit in the
    /// list matching nothing while its owner believes the origin is allowed.
    /// A `*` is refused for the same reason: a URL's host may hold one, so
    /// `https://*.cdn.example` would be read as that one odd name and not as
    /// the wildcard it was meant as. The error says which entry, what is
    /// wrong with it and the byte it is at.
    pub fn new<S: AsRef<str>>(listed: impl IntoIterator<Item = S>) -> Result<Self, NotAnOrigin> {
        list::read(listed, form)
            .map(|listed| Self { listed, most: 1 })
            .map_err(|refused| NotAnOrigin { refused })
    }

    /// The same origins, with a request sent with them following at most
    /// `most` redirects, in its own origin and to these. None makes every
    /// redirect the answer.
    #[must_use]
    pub fn redirects(self, most: u8) -> Self {
        Self { most, ..self }
    }

    /// Whether the origin of `url`, spelled any way a URL may spell it, is
    /// on the list.
    ///
    /// For an application that judges an address before it stores it, by
    /// the same rule a redirect is held to.
    #[must_use]
    pub fn lists(&self, url: &str) -> bool {
        origin(url).is_some_and(|origin| self.listed.contains(&origin))
    }

    /// Every origin on the list, in the form it is matched in, in order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.listed.iter().map(String::as_str)
    }

    /// The most redirects a request sent with these follows.
    pub(crate) const fn most(&self) -> u8 {
        self.most
    }

    /// Whether a request that began at the origin `own` may follow a
    /// redirect to `next`: to its own origin, or to one on the list.
    pub(crate) fn lead(&self, own: &str, next: &SecretText) -> bool {
        origin(&next.expose()).is_some_and(|next| next == own || self.listed.contains(&next))
    }
}

/// The origin of `url` as it is matched, or nothing where it has none that
/// a request can be sent to.
pub(crate) fn origin(url: &str) -> Option<String> {
    Url::parse(url).ok().as_ref().and_then(of)
}

/// The origin of `url`, read already, as it is matched, or nothing where it
/// is not an `http` or `https` URL. Such a URL always has a host: the
/// parser refuses one without.
///
/// Every origin this crate compares or shows is written here, so two that
/// are the same origin are the same text, and two that are not are not:
/// its scheme, its host in ASCII, and its port where that is not the
/// scheme's own.
pub(crate) fn of(url: &Url) -> Option<String> {
    matches!(url.scheme(), "http" | "https").then(|| url.origin().ascii_serialization())
}

/// `entry` as the origin it names, or what is wrong with it where it is
/// more or less than one, and the byte of it the fault is at.
///
/// The host is read as it is written, before the URL parser settles it, and
/// held to the rule every list holds its hosts to: a name as DNS writes it,
/// or an address. The rest of the entry is read by the URL parser.
fn form(entry: &str) -> Result<String, Misread> {
    let alone = (EntryFault::Origin, 0);
    let (start, host) = written_host(entry).ok_or(alone)?;
    // Neither sum passes the entry's length: `start` and the fault's byte
    // are each inside it.
    list::host(host).map_err(|(fault, at)| (fault, start.saturating_add(at)))?;
    let url = Url::parse(entry).map_err(|_| alone)?;
    let bare = url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none();
    if bare {
        of(&url).ok_or(alone)
    } else {
        Err(alone)
    }
}

/// The host of `entry` as it is written, and the byte of `entry` it begins
/// at, where `entry` is written as an origin begins: `http` or `https`,
/// `://`, and a host with no user before it. What follows the host, a port
/// or a path, is the URL parser's to read.
fn written_host(entry: &str) -> Option<(usize, &str)> {
    let (scheme, rest) = entry.split_once("://")?;
    let web = scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https");
    let authority = rest.split(['/', '?', '#', '\\']).next()?;
    if !web || authority.contains('@') {
        return None;
    }
    // An IPv6 address is bracketed, so its colons are no port's.
    let host = match authority.find(']') {
        Some(end) if authority.starts_with('[') => authority.get(..=end).unwrap_or(authority),
        _ => authority.split(':').next().unwrap_or(authority),
    };
    Some((entry.len().saturating_sub(rest.len()), host))
}

/// An entry of a list of origins that is not an origin.
///
/// It says where the entry stands, what is wrong with it and the byte of
/// the entry the fault is at, and not what the entry says: an entry that is
/// not an origin may be a whole URL, and a URL may carry a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAnOrigin {
    refused: Refused,
}

impl NotAnOrigin {
    /// Where the entry stands in the list, the first being 1.
    #[must_use]
    pub const fn place(&self) -> usize {
        self.refused.place
    }

    /// What is wrong with the entry: that it is no origin on its own, or
    /// what is wrong with its host, as a host list says it. Where the host
    /// is written as a name and is not a host name, the host name's own
    /// fault, as `lunarlight_http::HostNameError` gives it.
    #[must_use]
    pub const fn reason(&self) -> EntryFault {
        self.refused.fault
    }

    /// The byte of the entry the fault is at, the first being 0: where the
    /// host is written as a name, the byte the host name's error is at,
    /// counted from the start of the entry; where something else is wrong
    /// with the host, the byte it begins at; and 0 where the entry is no
    /// origin on its own.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.refused.at
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one; its
    /// [`reason`](Self::reason) says what is wrong.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "not_an_origin"
    }
}

impl fmt::Display for NotAnOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "origin number {} on the list is not a scheme and a host, with any port, on their own",
            self.place()
        )?;
        match list::detail(self.reason(), self.at()) {
            Some(detail) => write!(f, ": {detail}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for NotAnOrigin {}

#[cfg(test)]
mod tests;
