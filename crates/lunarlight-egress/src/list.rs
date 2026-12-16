//! How an allow-list is read, whatever it lists.
//!
//! [`Hosts`](crate::Hosts) and [`Origins`](crate::Origins) are each a set of
//! entries in the form they are matched in. Both read the host an entry
//! names by one rule, and both refuse an entry the same way, so the rules
//! are here once: an entry that is not what the list holds is refused by
//! its place, with what is wrong with it and the byte it is at, and never
//! by what it says.
//!
//! A host on a list is written once by someone who means it, so it is held
//! to the strict grammar: a name is a host name as DNS writes it, read by
//! `lunarlight_http::HostName`, and an entry a URL parser would also take,
//! such as `bücher.example`, `a_b.example` or `a..b`, is refused rather
//! than read into a name its owner did not write. That refuses a `*` too:
//! a URL's host may hold one, so an entry written as a wildcard would
//! otherwise be read as that one odd name, and sit in the list matching
//! nothing while its owner believes it matches many. An address is written
//! as an address is, `192.88.99.10` or `[2000::7]`: the spellings a URL
//! parser also reads as one, such as `127.1`, `0x7f000001`, `0177.0.0.1`
//! or `１２７.0.0.1`, are refused as a name a URL parser alone takes is,
//! because whoever writes `127.1` on a list may not know it is
//! `127.0.0.1`. A host a request is
//! sent to is read as its URL reads it, so the list and a request agree
//! about every spelling the URL parser settles.

use std::collections::BTreeSet;
use std::fmt;
use std::net::{IpAddr, Ipv6Addr};

use lunarlight_http::HostName;
use lunarlight_http::base::bracketed;
use lunarlight_http::host::Fault;
use lunarlight_idna::Options;
use lunarlight_url::Host;

/// What is wrong with an entry of a list of hosts or of origins.
///
/// It says what is wrong and not what the entry says: an entry may be a
/// whole URL, and a URL may carry a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EntryFault {
    /// The host is written as a name and is not a host name as DNS writes
    /// it, for the reason the [`Fault`] gives.
    Name(Fault),
    /// The host is an address, or what a URL parser reads as one or tries
    /// to, and is not written as an address is: four decimal numbers from 0
    /// to 255 with no zero before a digit, or IPv6 text as RFC 4291 writes
    /// it, in brackets or without.
    Address,
    /// The host is a host name with an A-label that writes no name UTS #46
    /// takes, such as `xn--a`. The URL Standard reads such a label as
    /// written, and browsers, Node and the Rust clients read it through
    /// UTS #46 and refuse it, so no request reaches the host.
    Unreached,
    /// The entry of a list of origins is not an origin on its own: it is
    /// not an `http` or `https` URL with a host, or carries a user, a path,
    /// a query or a fragment.
    Origin,
}

impl EntryFault {
    /// The fault's name, in `snake_case`: the word a caller matches on,
    /// the same in every language whatever the message is worded as. A
    /// name's fault is named as the host name's error names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Name(fault) => fault.kind(),
            Self::Address => "address",
            Self::Unreached => "unreached",
            Self::Origin => "not_an_origin",
        }
    }
}

/// What is wrong, as a sentence without its full stop and without the byte
/// it is at. A name's fault is said in the host name's own words.
impl fmt::Display for EntryFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(fault) => fmt::Display::fmt(fault, f),
            Self::Address => f.write_str("the host is not written as an address is"),
            Self::Unreached => f.write_str("the host has an A-label no client reaches"),
            Self::Origin => {
                f.write_str("the entry is not a scheme and a host, with any port, on their own")
            }
        }
    }
}

/// What is wrong with an entry and the byte it is at, where that says more
/// than the error's own sentence: an entry that is no origin on its own is
/// all an error about an origin already says.
pub(crate) fn detail(fault: EntryFault, at: usize) -> Option<String> {
    (fault != EntryFault::Origin).then(|| format!("{fault}, at byte {at}"))
}

/// An entry of a list that is refused: where it stands, what is wrong with
/// it, and the byte of the entry the fault is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Refused {
    pub(crate) place: usize,
    pub(crate) fault: EntryFault,
    pub(crate) at: usize,
}

/// What is wrong with an entry, and the byte of it the fault is at.
pub(crate) type Misread = (EntryFault, usize);

/// The entries of `listed`, each in the form `form` gives it, or the first
/// that has none, by its place, the first being 1.
///
/// An entry is refused by where it stands and not by what it says: one that
/// is not what the list holds may be a whole URL, and a URL may carry a
/// credential.
pub(crate) fn read<S: AsRef<str>>(
    listed: impl IntoIterator<Item = S>,
    form: impl Fn(&str) -> Result<String, Misread>,
) -> Result<BTreeSet<String>, Refused> {
    listed
        .into_iter()
        .enumerate()
        .map(|(at, given)| {
            form(given.as_ref()).map_err(|(fault, byte)| Refused {
                place: at.saturating_add(1),
                fault,
                at: byte,
            })
        })
        .collect()
}

/// `host`, the host an entry names as it is written, in the form it is
/// matched in: a host name in lower case without the dot of the root, or
/// an address as a URL writes it. Where it is neither, what is wrong and
/// the byte of `host` it is at.
pub(crate) fn host(host: &str) -> Result<String, Misread> {
    if let Some(address) = address(host) {
        return Ok(address.to_string());
    }
    match HostName::new(host) {
        Ok(name) => {
            // The grammar takes an A-label as written, and so does the URL
            // Standard. Browsers, Node and the Rust clients read the name
            // through UTS #46 as a browser does, which refuses an A-label
            // that writes no name it takes: a name it does not give back as
            // written is one no request reaches, so it is refused rather
            // than listed.
            let folded = name.folded();
            let reached = lunarlight_idna::to_ascii(&folded, Options::new());
            if reached.as_deref() == Ok(folded.as_str()) {
                Ok(folded)
            } else {
                Err((EntryFault::Unreached, 0))
            }
        }
        // What is bracketed, ends in a number or is read by a URL as an
        // address was meant as one, and is refused as an address is, so
        // its owner reads that it is the spelling that is wrong.
        Err(refused) => {
            let meant = host.starts_with('[')
                || refused.reason() == Fault::Numeric
                || matches!(url_host(host), Some(Host::Ipv4(_) | Host::Ipv6(_)));
            if meant {
                Err((EntryFault::Address, 0))
            } else {
                Err((EntryFault::Name(refused.reason()), refused.at()))
            }
        }
    }
}

/// `host` as an address, where it is written as one is: four decimal
/// numbers from 0 to 255 with no zero before a digit, parted by dots, or
/// IPv6 text as RFC 4291 writes it, in brackets or without. These are the
/// spellings `lunarlight_ip::read` reads, and nothing else: no fewer parts,
/// no octal or hexadecimal, no digits of another script, no zone.
fn address(host: &str) -> Option<Host> {
    let inner = bracketed(host);
    match (lunarlight_ip::read(inner.unwrap_or(host)).ok()?, inner) {
        (IpAddr::V4(address), None) => Some(Host::Ipv4(address)),
        (IpAddr::V6(address), _) => Some(Host::Ipv6(address)),
        (IpAddr::V4(_), Some(_)) => None,
    }
}

/// `host` as a URL reads it, where it does. An IPv6 address may be written
/// without its brackets.
pub(crate) fn url_host(host: &str) -> Option<Host> {
    match host.parse::<Ipv6Addr>() {
        Ok(address) => Some(Host::Ipv6(address)),
        Err(_) => Host::parse(host).ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upper(given: &str) -> Result<String, Misread> {
        if given.is_empty() {
            Err((EntryFault::Origin, 0))
        } else {
            Ok(given.to_uppercase())
        }
    }

    #[test]
    fn each_entry_is_read_into_its_form_once() {
        let listed = read(["b", "a", "B"], upper).unwrap();
        assert_eq!(listed.into_iter().collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(read(Vec::<String>::new(), upper), Ok(BTreeSet::new()));
    }

    #[test]
    fn the_first_entry_that_is_none_is_refused_by_its_place() {
        let refused = |place| {
            Err(Refused {
                place,
                fault: EntryFault::Origin,
                at: 0,
            })
        };
        assert_eq!(read(["", "a"], upper), refused(1));
        assert_eq!(read(["a", "b", "", ""], upper), refused(3));
    }

    #[test]
    fn a_host_is_a_name_dns_writes_or_an_address() {
        for (written, form) in [
            ("API.Example", "api.example"),
            ("api.example.", "api.example"),
            ("xn--bcher-kva.example", "xn--bcher-kva.example"),
            ("localhost", "localhost"),
            ("192.88.99.10", "192.88.99.10"),
            ("[2000:0::7]", "[2000::7]"),
            ("2000::7", "[2000::7]"),
            ("[2000:0:0:0:0:0:0:7]", "[2000::7]"),
            ("[2000::0007]", "[2000::7]"),
            ("[2000::A]", "[2000::a]"),
            ("::ffff:192.88.99.10", "[::ffff:c058:630a]"),
            ("0.0.0.0", "0.0.0.0"),
            ("255.255.255.255", "255.255.255.255"),
        ] {
            assert_eq!(host(written).as_deref(), Ok(form), "{written:?}");
        }
    }

    /// A name's fault is the host name's own, at its own byte.
    #[test]
    fn a_host_that_is_neither_says_what_is_wrong_and_where() {
        for (refused, fault, at) in [
            ("", Fault::Empty, 0),
            ("bücher.example", Fault::Character, 1),
            ("a_b.example", Fault::Character, 1),
            ("a..b", Fault::EmptyLabel, 2),
            ("*.api.example", Fault::Character, 0),
            ("api.*", Fault::Character, 4),
            ("api.example:443", Fault::Character, 11),
            ("-api.example", Fault::Hyphen, 0),
            ("api.xn--", Fault::Hyphen, 7),
        ] {
            assert_eq!(
                host(refused),
                Err((EntryFault::Name(fault), at)),
                "{refused:?}"
            );
        }
        for address in [
            "127.1",
            "0x7f.1",
            "0x7f000001",
            "2130706433",
            "0177.0.0.1",
            "01.2.3.4",
            "127.000.0.1",
            "１２７.0.0.1",
            "127.0.0.1.",
            "256.0.0.1",
            "1.2.3.4.5",
            "api.0x7f",
            "[2000::7",
            "[2000::00007]",
            "[127.0.0.1]",
            "[fe80::1%1]",
            "[2000::7]]",
        ] {
            assert_eq!(host(address), Err((EntryFault::Address, 0)), "{address:?}");
        }
        for unreached in ["xn--a.example", "api.XN--A"] {
            assert_eq!(
                host(unreached),
                Err((EntryFault::Unreached, 0)),
                "{unreached:?}"
            );
        }
        assert_eq!(
            host("XN--BCHER-KVA.example").as_deref(),
            Ok("xn--bcher-kva.example")
        );
    }

    #[test]
    fn each_fault_has_a_name_and_says_what_it_is() {
        for (fault, name, said) in [
            (
                EntryFault::Name(Fault::Hyphen),
                "hyphen",
                "the host name has a label that begins or ends with a hyphen",
            ),
            (
                EntryFault::Address,
                "address",
                "the host is not written as an address is",
            ),
            (
                EntryFault::Unreached,
                "unreached",
                "the host has an A-label no client reaches",
            ),
            (
                EntryFault::Origin,
                "not_an_origin",
                "the entry is not a scheme and a host, with any port, on their own",
            ),
        ] {
            assert_eq!(fault.name(), name);
            assert_eq!(fault.to_string(), said);
        }
    }

    #[test]
    fn the_detail_is_the_fault_and_its_byte_unless_the_entry_is_no_origin() {
        assert_eq!(
            detail(EntryFault::Address, 3).as_deref(),
            Some("the host is not written as an address is, at byte 3")
        );
        assert_eq!(detail(EntryFault::Origin, 0), None);
    }
}
