//! The only hosts a request may lead to.
//!
//! A host is matched exactly, by the name a resolver would be asked for.
//! A name on the list is a host name as DNS writes it, read by
//! `lunarlight_http::HostName`: labels of ASCII letters, digits and hyphens,
//! with a name in another script written in its ASCII form, its A-labels
//! (`xn--bcher-kva.example`). A list is written once by someone who means
//! each entry, so it is held to the strict grammar: an entry a URL parser
//! would also take, such as `bücher.example`, `a_b.example` or `a..b`, is
//! refused rather than read into a name its owner did not write. An address
//! on the list is written as an address is, `192.88.99.10` or `[2000::7]`,
//! and `127.1`, which a URL parser reads as `127.0.0.1`, is refused for the
//! same reason. A request's host is read as its URL reads it, so the list
//! and a request agree about every spelling the URL parser settles: case
//! does not count, a name in another script is its A-labels, and a request
//! to `127.1` is judged as one to `127.0.0.1`. One trailing dot is left out on both
//! sides, because `api.example.` is the fully qualified spelling of
//! `api.example` and names the same host.
//!
//! Nothing else is loosened. There are no wildcards: `api.example` lets
//! neither `www.api.example` nor `example` through, because whoever can make
//! a name beneath a listed one (a user's page on a shared domain, a record
//! left pointing at a released machine) would otherwise be listed too, and a
//! list is only worth what can be read off it. The port and the scheme are
//! not part of a host, so the list says which machines may be reached and
//! the rest of the policy says how.
//!
//! The list narrows what the policy allows and never widens it: a listed host
//! is still refused where it leads inward and the policy does not allow that.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_http::host::unrooted;

use crate::destination::Destination;
use crate::list::{self, EntryFault, Refused};
use crate::outward::Inward;

/// The only hosts a request may lead to, on its first request and on every
/// redirect it follows.
///
/// An empty list lets nothing through: a list that came out empty is a
/// mistake, and reading it as no list would let every host through.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hosts(BTreeSet<String>);

impl Hosts {
    /// The hosts `listed`, each a host name or an address: `api.example`,
    /// `xn--bcher-kva.example`, `192.88.99.10`, `[2000::7]`. An IPv4 address
    /// is four decimal numbers with no zero before a digit, and an IPv6
    /// address is written as RFC 4291 writes it, in brackets or without.
    ///
    /// # Errors
    ///
    /// Where an entry is not a host on its own: it is empty, or carries a
    /// scheme, a port, a path or a user, or is neither a host name nor an
    /// address written as one is. Refused here so that a mistyped entry
    /// cannot sit in the list matching nothing while its owner believes the
    /// host is allowed. For the same reason an A-label that a URL does not
    /// decode is refused, since no request can reach it, and so is a `*`:
    /// `*.api.example` is no host name, and was meant as a wildcard. The
    /// error says which entry, what is wrong with it and the byte it is at.
    pub fn new<S: AsRef<str>>(listed: impl IntoIterator<Item = S>) -> Result<Self, NotAHost> {
        list::read(listed, list::host)
            .map(Self)
            .map_err(NotAHost::refused)
    }

    /// Whether `host`, spelled any way a URL may spell it, is on the list.
    ///
    /// For an application that judges a host before it stores it, by the same
    /// rule the policy is held to.
    #[must_use]
    pub fn lists(&self, host: &str) -> bool {
        self.admit_host(host).is_ok()
    }

    /// Every host on the list, in the form it is matched in, in order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    /// Nothing where `destination` leads to a listed host.
    pub(crate) fn admit(&self, destination: &Destination) -> Result<(), Inward> {
        let host = unrooted(destination.host());
        if self.0.contains(host) {
            Ok(())
        } else {
            Err(Inward::Unlisted(host.to_owned()))
        }
    }
}

impl Hosts {
    /// Nothing where `host`, as a connection names it, is on the list: a
    /// host name, or an address with or without its brackets. What
    /// [`lists`](Self::lists) answers, with why where it is not.
    pub(crate) fn admit_host(&self, host: &str) -> Result<(), Inward> {
        let host = reached_form(host).ok_or(Inward::Nameless)?;
        if self.0.contains(&host) {
            Ok(())
        } else {
            Err(Inward::Unlisted(host))
        }
    }
}

/// `host` as a URL's host is read, in the form it is matched in.
fn reached_form(host: &str) -> Option<String> {
    let host = list::url_host(host)?;
    Some(unrooted(&host.to_string()).to_owned())
}

/// An entry of a host list that is not a host, or of a list of hosts of one
/// label that has more.
///
/// It says where the entry stands, what is wrong with it and the byte of
/// the entry the fault is at, and not what the entry says: an entry that is
/// not a host may be a whole URL, and a URL may carry a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAHost {
    refused: Refused,
}

impl NotAHost {
    /// The entry `refused` says is no host its list holds.
    pub(crate) const fn refused(refused: Refused) -> Self {
        Self { refused }
    }

    /// Where the entry stands in the list, the first being 1.
    #[must_use]
    pub const fn place(&self) -> usize {
        self.refused.place
    }

    /// What is wrong with the entry. Where it is written as a name and is
    /// not a host name, the host name's own fault, as
    /// `lunarlight_http::HostNameError` gives it.
    #[must_use]
    pub const fn reason(&self) -> EntryFault {
        self.refused.fault
    }

    /// The byte of the entry the fault is at, the first being 0: where the
    /// entry is written as a name, the byte the host name's error is at;
    /// otherwise 0, where the host begins.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.refused.at
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one; its
    /// [`reason`](Self::reason) says what is wrong.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "not_a_host"
    }
}

impl fmt::Display for NotAHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A host with more labels than its list takes is a host on its own.
        if self.reason() == EntryFault::Labels {
            let (place, fault, at) = (self.place(), self.reason(), self.at());
            return write!(f, "host number {place} on the list: {fault}, at byte {at}");
        }
        // Every fault of a host has a detail: only an origin's has none.
        let detail = list::detail(self.reason(), self.at())
            .map(|detail| format!(": {detail}"))
            .unwrap_or_default();
        write!(
            f,
            "host number {} on the list is not a name or an address on its own{detail}",
            self.place()
        )
    }
}

impl std::error::Error for NotAHost {}

#[cfg(test)]
mod tests;
