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
//! is read as a URL reads it, so `127.1` is `127.0.0.1`. A request's host is
//! read as its URL reads it, so the list and a request agree about every
//! spelling the URL parser settles: case does not count, and a name in
//! another script is its A-labels. One trailing dot is left out on both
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
use std::net::Ipv6Addr;

use lunarlight_http::HostName;
use url::Host;

use crate::destination::Destination;
use crate::list;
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
    /// `xn--bcher-kva.example`, `192.88.99.10`, `[2000::7]`. An IPv6 address
    /// may also be written without its brackets.
    ///
    /// # Errors
    ///
    /// Where an entry is not a host on its own: it is empty, or carries a
    /// scheme, a port, a path or a user, or is neither a host name nor an
    /// address. Refused here so that a mistyped entry cannot sit in the list
    /// matching nothing while its owner believes the host is allowed. For the
    /// same reason an A-label that a URL does not decode is refused, since no
    /// request can reach it, and so is a `*`: `*.api.example` is no host name,
    /// and was meant as a wildcard.
    pub fn new<S: AsRef<str>>(listed: impl IntoIterator<Item = S>) -> Result<Self, NotAHost> {
        list::read(listed, listed_form)
            .map(Self)
            .map_err(|place| NotAHost { place })
    }

    /// Whether `host`, spelled any way a URL may spell it, is on the list.
    ///
    /// For an application that judges a host before it stores it, by the same
    /// rule the policy is held to.
    #[must_use]
    pub fn lists(&self, host: &str) -> bool {
        list::entry(host, reached_form).is_some_and(|host| self.0.contains(&host))
    }

    /// Every host on the list, in the form it is matched in, in order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    /// Nothing where `destination` leads to a listed host.
    pub(crate) fn admit(&self, destination: &Destination) -> Result<(), Inward> {
        let host = unqualified(destination.host());
        if self.0.contains(host) {
            Ok(())
        } else {
            Err(Inward::Unlisted(host.to_owned()))
        }
    }
}

/// `entry`, an entry of the list, in the form it is matched in: a host name
/// in lower case, or an address as a URL writes it.
fn listed_form(entry: &str) -> Option<String> {
    match HostName::new(entry) {
        Ok(name) => {
            // The grammar takes an A-label as written; a URL decodes it. One
            // that does not decode, or reads as another name, is a name no
            // request reaches, so it is refused rather than listed.
            let folded = name.folded();
            let reached = reached_form(&folded)?;
            (reached == folded).then_some(folded)
        }
        Err(_) => match url_host(entry)? {
            Host::Domain(_) => None,
            address => Some(address.to_string()),
        },
    }
}

/// `host` as a URL's host is read, in the form it is matched in.
fn reached_form(host: &str) -> Option<String> {
    let host = url_host(host)?;
    Some(unqualified(&host.to_string()).to_owned())
}

/// `host` as a URL reads it, where it does. An IPv6 address may be written
/// without its brackets.
fn url_host(host: &str) -> Option<Host> {
    match host.parse::<Ipv6Addr>() {
        Ok(address) => Some(Host::Ipv6(address)),
        Err(_) => Host::parse(host).ok(),
    }
}

/// `host` without the one trailing dot that makes a name fully qualified.
fn unqualified(host: &str) -> &str {
    host.strip_suffix('.').unwrap_or(host)
}

/// An entry of a host list that is not a host.
///
/// It says where the entry stands and not what it says: an entry that is not
/// a host may be a whole URL, and a URL may carry a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAHost {
    place: usize,
}

impl NotAHost {
    /// Where the entry stands in the list, the first being 1.
    #[must_use]
    pub const fn place(&self) -> usize {
        self.place
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "not_a_host"
    }
}

impl fmt::Display for NotAHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "host number {} on the list is not a name or an address on its own",
            self.place
        )
    }
}

impl std::error::Error for NotAHost {}

#[cfg(test)]
mod tests;
