//! The only hosts a request may lead to.
//!
//! A host is matched exactly, by the name a resolver would be asked for.
//! Each entry is read as a URL's host is read, so the list and a request
//! agree about every spelling the URL parser settles: case does not count,
//! a name in another script is its ASCII (punycode) form, and an address is
//! the address however it is written (`127.1` is `127.0.0.1`). One trailing
//! dot is left out on both sides, because `api.example.` is the fully
//! qualified spelling of `api.example` and names the same host.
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
    /// The hosts `listed`, each a name or an address as a URL writes its host:
    /// `api.example`, `bücher.example`, `192.88.99.10`, `[2000::7]`. An IPv6
    /// address may also be written without its brackets.
    ///
    /// # Errors
    ///
    /// Where an entry is not a host on its own: it is empty, or carries a
    /// scheme, a port, a path or a user, or a character no host name has.
    /// Refused here so that a mistyped entry cannot sit in the list matching
    /// nothing while its owner believes the host is allowed. A `*` is refused
    /// for the same reason: a URL's host may hold one, so `*.api.example`
    /// would be read as that one odd name and not as the wildcard it was
    /// meant as.
    pub fn new<S: AsRef<str>>(listed: impl IntoIterator<Item = S>) -> Result<Self, NotAHost> {
        list::read(listed, form)
            .map(Self)
            .map_err(|place| NotAHost { place })
    }

    /// Whether `host`, spelled any way a URL may spell it, is on the list.
    ///
    /// For an application that judges a host before it stores it, by the same
    /// rule the policy is held to.
    #[must_use]
    pub fn lists(&self, host: &str) -> bool {
        list::entry(host, form).is_some_and(|host| self.0.contains(&host))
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

/// `entry` as a URL's host is read, in the form it is matched in.
fn form(entry: &str) -> Option<String> {
    let host = match entry.parse::<Ipv6Addr>() {
        Ok(address) => Host::Ipv6(address),
        Err(_) => Host::parse(entry).ok()?,
    };
    Some(unqualified(&host.to_string()).to_owned())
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
