//! The hosts a secret may be sent to, and why a request that would send it
//! anywhere else is refused.
//!
//! A key is read under a name a configuration gives, and sent to a URL the
//! same configuration gives. A change that keeps the name and writes
//! another URL sends the real key to whoever answers there, and nothing in
//! the key says it was never meant for them. So the code that reads a
//! secret says where it may go, in its own source and not in the
//! configuration, and the secret carries that with it: [`Bound`] is the
//! hosts, and every type a secret reaches a request through asks it before
//! the request leaves, and again before a redirect is followed.
//!
//! A host is written as a list of hosts writes one, read by [`Host::read`]:
//! a host name as DNS writes it, with a name in another script written in
//! its ASCII form, its A-labels (`xn--bcher-kva.example`), or an address
//! written as an address is, `192.88.99.10` or `[2000::7]`. It is matched
//! exactly. There are no wildcards: `api.example` lets neither
//! `www.api.example` nor `example` through, because whoever can make a name
//! beneath a listed one would otherwise be listed too. Case does not
//! count, one dot of the root after the last label is left out on both
//! sides, and an IPv6 address is the same address however its groups are
//! written.
//!
//! A port is no part of a host: a secret bound to a host goes to any port
//! of it, since the machine is the same and the port is the URL's to say.
//! The scheme is `https`, and plain `http` only where the binding says so
//! ([`Bound::over_plain`]), because a secret sent in the clear is read by
//! whoever is on the way, whatever host it was meant for.
//!
//! The host a request is sent to is held to the same grammar: one that is
//! not written as a name or an address is on no list, so a secret bound to
//! hosts does not go there. A spelling only a URL parser settles, such as
//! `127.1`, is refused rather than read into the address it stands for.

use std::collections::BTreeSet;
use std::fmt;
use std::net::IpAddr;

use lunarlight_idna::Options;
use lunarlight_idna::host::{Fault, Rules, check};

/// A host as a list of hosts writes one, in the form it is matched in: a
/// host name in lower case without the dot of the root, or an address.
///
/// It is the one reading of a host on a list, for the hosts a secret is
/// bound to and for every other list that names hosts, so that all of them
/// take and refuse the same entries.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Host {
    /// A host name, in lower case and without the dot of the root.
    Name(String),
    /// An address, whichever way its text was written.
    Address(IpAddr),
}

impl Host {
    /// `text` as the host it names.
    ///
    /// An address is four decimal numbers from 0 to 255 with no zero before
    /// a digit, parted by dots, or IPv6 text as RFC 4291 writes it, in
    /// brackets or without: the spellings `lunarlight_ip::read` reads, and
    /// nothing else. A name is a host name as DNS writes it, with one dot
    /// of the root taken, held to the grammar of
    /// `lunarlight_idna::host::check`.
    ///
    /// The grammar takes an A-label as written, and so does the URL
    /// Standard. Browsers, Node and the Rust clients read a name through
    /// UTS #46 as a browser does, which refuses an A-label that writes no
    /// name it takes: a name it does not give back as written is one no
    /// request reaches, so it is refused rather than listed.
    ///
    /// # Errors
    ///
    /// What is wrong with `text` and the byte of it the fault is at, where
    /// it is neither. What is bracketed or ends in a number was meant as an
    /// address, and is refused as one is, so its writer reads that it is
    /// the spelling that is wrong.
    pub fn read(text: &str) -> Result<Self, (HostFault, usize)> {
        if let Some(address) = address(text) {
            return Ok(Self::Address(address));
        }
        match check(text, Rules::new().rooted()) {
            Ok(()) => {
                let folded = text.strip_suffix('.').unwrap_or(text).to_ascii_lowercase();
                let reached = lunarlight_idna::to_ascii(&folded, Options::new());
                if reached.as_deref() == Ok(folded.as_str()) {
                    Ok(Self::Name(folded))
                } else {
                    Err((HostFault::Unreached, 0))
                }
            }
            Err((fault, _)) if text.starts_with('[') || fault == Fault::Numeric => {
                Err((HostFault::Address, 0))
            }
            Err((fault, at)) => Err((HostFault::Name(fault), at)),
        }
    }
}

/// `text` as an address, where it is written as one is, in brackets where
/// it is an IPv6 address written in them. An IPv4 address is never
/// bracketed.
fn address(text: &str) -> Option<IpAddr> {
    let inner = text
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'));
    match (lunarlight_ip::read(inner.unwrap_or(text)).ok()?, inner) {
        (IpAddr::V4(_), Some(_)) => None,
        (address, _) => Some(address),
    }
}

/// The host as it is matched: a name as it is, an IPv4 address in its four
/// numbers, and an IPv6 address in brackets, as RFC 5952 writes one.
///
/// A host is no secret: it is what a resolver is asked for in the open.
impl fmt::Display for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(name) => f.write_str(name),
            Self::Address(IpAddr::V4(address)) => write!(f, "{address}"),
            Self::Address(IpAddr::V6(address)) => write!(f, "[{address}]"),
        }
    }
}

/// What is wrong with a text that is no host on a list.
///
/// It says what is wrong and not what the text says: a text that is no
/// host may be a whole URL, and a URL may carry a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HostFault {
    /// It is written as a name and is not a host name as DNS writes it, for
    /// the reason the [`Fault`] gives.
    Name(Fault),
    /// It is bracketed or ends in a number, as an address does, and is not
    /// written as an address is.
    Address,
    /// It is a host name with an A-label that writes no name UTS #46 takes,
    /// such as `xn--a`, so no request reaches it.
    Unreached,
}

impl HostFault {
    /// The fault's name, in `snake_case`: the word a caller matches on, the
    /// same in every language whatever the message is worded as. A name's
    /// fault is named as the host name's own check names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Name(fault) => fault.kind(),
            Self::Address => "address",
            Self::Unreached => "unreached",
        }
    }
}

/// What is wrong, as a sentence without its full stop and without the byte
/// it is at. A name's fault is said in the host name's own words.
impl fmt::Display for HostFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(fault) => fmt::Display::fmt(fault, f),
            Self::Address => f.write_str("the host is not written as an address is"),
            Self::Unreached => f.write_str("the host has an A-label no client reaches"),
        }
    }
}

/// The only hosts a secret may be sent to, and whether it may go to them
/// over plain `http`.
///
/// It is made by the code that reads the secret, which knows the service
/// the secret is for, and is carried by the secret from then on
/// ([`Secret::bound_to`](crate::Secret::bound_to)). An empty list lets the
/// secret go nowhere: a list that came out empty is a mistake, and reading
/// it as no list would let the secret go anywhere.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Bound {
    hosts: BTreeSet<Host>,
    plain: bool,
}

impl Bound {
    /// The hosts `hosts`, each a host name or an address as [`Host::read`]
    /// reads one, reached over `https` alone.
    ///
    /// ```
    /// use lunarlight_secret::Bound;
    ///
    /// let bound = Bound::new(["API.Example.", "[2000:0::7]"])?;
    /// let hosts: Vec<String> = bound.hosts().map(ToString::to_string).collect();
    /// assert_eq!(hosts, ["api.example", "[2000::7]"]);
    /// assert!(bound.admits(Some("api.example"), true));
    /// assert!(!bound.admits(Some("api.example"), false));
    /// assert!(!bound.admits(Some("www.api.example"), true));
    /// assert_eq!(Bound::new(["*.api.example"]).unwrap_err().kind(), "not_a_host");
    /// # Ok::<(), lunarlight_secret::BoundError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Where an entry is not a host on its own: it is empty, or carries a
    /// scheme, a port, a path or a user, or is neither a host name nor an
    /// address written as one is. Refused here, where the secret is bound,
    /// so that a mistyped entry cannot sit in the list matching nothing
    /// while its writer believes the host is allowed. A `*` is refused for
    /// the same reason: it was meant as a wildcard, and there are none. The
    /// error says which entry, what is wrong with it and the byte it is at,
    /// and never the entry.
    pub fn new<S: AsRef<str>>(hosts: impl IntoIterator<Item = S>) -> Result<Self, BoundError> {
        let mut read = BTreeSet::new();
        for (before, entry) in hosts.into_iter().enumerate() {
            let host = Host::read(entry.as_ref()).map_err(|(fault, at)| BoundError {
                place: before.saturating_add(1),
                fault,
                at,
            })?;
            read.insert(host);
        }
        Ok(Self {
            hosts: read,
            plain: false,
        })
    }

    /// The same hosts, reached over plain `http` as well as `https`: for a
    /// service on a network the caller trusts that serves no TLS, or a
    /// stand-in for one that listens on this machine in a test.
    ///
    /// Said here and nowhere else, so that a URL written with `http` where
    /// `https` was meant does not send the secret in the clear.
    #[must_use]
    pub const fn over_plain(mut self) -> Self {
        self.plain = true;
        self
    }

    /// Every host, in the form it is matched in, in order.
    pub fn hosts(&self) -> impl Iterator<Item = &Host> {
        self.hosts.iter()
    }

    /// Whether the secret may go over plain `http`.
    #[must_use]
    pub const fn takes_plain(&self) -> bool {
        self.plain
    }

    /// What both this and `other` let through: the hosts that are on both
    /// lists, over plain `http` only where both take it.
    ///
    /// It is the binding of a value made from two secrets, which may go
    /// only where each of them may, and of a secret bound a second time: a
    /// binding is narrowed and never widened.
    #[must_use]
    pub fn narrowed(&self, other: &Self) -> Self {
        Self {
            hosts: self.hosts.intersection(&other.hosts).cloned().collect(),
            plain: self.plain && other.plain,
        }
    }

    /// Whether a secret bound to these hosts may be sent to `host`, the
    /// host of a request's URL as it is written, over `https` where
    /// `secure` says so and over plain `http` otherwise. Nothing for `host`
    /// is a URL with no host that every reader of it finds.
    ///
    /// For an application that judges a URL before it stores it, by the
    /// rule a request is held to.
    #[must_use]
    pub fn admits(&self, host: Option<&str>, secure: bool) -> bool {
        self.misdirected(None, host, secure).is_none()
    }

    /// Why the secret named `name` may not be sent to `host`, or nothing
    /// where it may: the one judgement every check of a bound secret makes,
    /// so that no two of them answer differently for one request.
    ///
    /// The host is read first, so a request over plain `http` to a host
    /// that is not listed is refused for the host.
    pub(crate) fn misdirected(
        &self,
        name: Option<&str>,
        host: Option<&str>,
        secure: bool,
    ) -> Option<Misdirected> {
        let refused = |kind, host: Option<&Host>| {
            Some(Misdirected {
                kind,
                name: name.map(str::to_owned),
                host: host.map(ToString::to_string),
            })
        };
        let Some(host) = host.and_then(|host| Host::read(host).ok()) else {
            return refused(MisdirectedKind::Hostless, None);
        };
        if !self.hosts.contains(&host) {
            return refused(MisdirectedKind::Unlisted, Some(&host));
        }
        if secure || self.plain {
            None
        } else {
            refused(MisdirectedKind::Plain, Some(&host))
        }
    }
}

/// An entry of the hosts a secret is bound to that is not a host.
///
/// It says where the entry stands, what is wrong with it and the byte of
/// the entry the fault is at, and not what the entry says: an entry that is
/// not a host may be a whole URL, and a URL may carry a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BoundError {
    place: usize,
    fault: HostFault,
    at: usize,
}

impl BoundError {
    /// Where the entry stands in the list, the first being 1.
    #[must_use]
    pub const fn place(&self) -> usize {
        self.place
    }

    /// What is wrong with the entry.
    #[must_use]
    pub const fn reason(&self) -> HostFault {
        self.fault
    }

    /// The byte of the entry the fault is at, the first being 0: where the
    /// entry is written as a name, the byte the host name's check names;
    /// otherwise 0, where the host begins.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one; its
    /// [`reason`](Self::reason) says what is wrong.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "not_a_host"
    }
}

impl fmt::Display for BoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "host number {} a secret is bound to is not a name or an address on its own: {}, at byte {}",
            self.place, self.fault, self.at
        )
    }
}

impl std::error::Error for BoundError {}

/// A bound secret that something carries, by its name and its hosts alone:
/// what a request keeps of a secret written into a part of it that holds
/// no secret as a value of its own, such as a body that is bytes.
///
/// It holds no value, so keeping one beside the bytes holds the secret
/// once, and it can be shown.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Carried {
    name: Option<String>,
    bound: Bound,
}

impl Carried {
    /// The secret named `name`, where it has a name, bound to `bound`.
    pub(crate) const fn new(name: Option<String>, bound: Bound) -> Self {
        Self { name, bound }
    }

    /// The name the secret's configuration gives it, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The hosts the secret may be sent to.
    #[must_use]
    pub const fn bound(&self) -> &Bound {
        &self.bound
    }

    /// Why the secret may not be sent to `host` over `https`, where
    /// `secure` says so, or plain `http`, or nothing where it may, as
    /// [`Secret::misdirected`](crate::Secret::misdirected) answers for the
    /// secret itself.
    #[must_use]
    pub fn misdirected(&self, host: Option<&str>, secure: bool) -> Option<Misdirected> {
        self.bound.misdirected(self.name(), host, secure)
    }
}

/// Why a bound secret is not sent where a request would take it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MisdirectedKind {
    /// The request's URL has no host that every reader of it finds, or one
    /// that is not written as a name or an address is.
    Hostless,
    /// The host is not one the secret is bound to.
    Unlisted,
    /// The host is one the secret is bound to, and the request is plain
    /// `http`, which the binding does not take.
    Plain,
}

impl MisdirectedKind {
    /// The kind's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hostless => "hostless",
            Self::Unlisted => "unlisted",
            Self::Plain => "plain",
        }
    }
}

/// A request that would send a bound secret to a host it is not bound to,
/// or in the clear, and so is not sent.
///
/// It names the secret by the name its configuration gives it and the host
/// by the form it is matched in, and holds no value: a secret's name is
/// what it is shown as wherever it would be, and a host is what a resolver
/// is asked for in the open.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Misdirected {
    kind: MisdirectedKind,
    name: Option<String>,
    host: Option<String>,
}

impl Misdirected {
    /// Why the secret is not sent.
    #[must_use]
    pub const fn reason(&self) -> MisdirectedKind {
        self.kind
    }

    /// The kind's name, as [`MisdirectedKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The name of the secret, where it has one.
    #[must_use]
    pub fn secret(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The host the request would have taken the secret to, in the form it
    /// is matched in. Nothing where the URL has none that can be read
    /// ([`MisdirectedKind::Hostless`]): what stands in a host's place there
    /// is not shown.
    #[must_use]
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }
}

impl fmt::Display for Misdirected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let host = self.host.as_deref().unwrap_or_default();
        let said = match self.kind {
            MisdirectedKind::Hostless => f.write_str(
                "a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds",
            ),
            MisdirectedKind::Unlisted => write!(
                f,
                "a secret bound to hosts goes to no other, and {host} is not one of them"
            ),
            MisdirectedKind::Plain => write!(
                f,
                "a secret bound to hosts goes over https alone, and the request to {host} is plain http"
            ),
        };
        // One answer for both halves: a formatter that fails ends the
        // sentence where it failed.
        said.and_then(|()| match &self.name {
            Some(name) => write!(f, ", in the secret {name}"),
            None => Ok(()),
        })
    }
}

impl std::error::Error for Misdirected {}

#[cfg(test)]
mod tests;
