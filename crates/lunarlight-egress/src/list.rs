//! How an allow-list is read, whatever it lists.
//!
//! [`Hosts`](crate::Hosts) and [`Origins`](crate::Origins) are each a set of
//! entries in the form they are matched in. Both read the host an entry
//! names by one rule, and both refuse the same two mistakes the same way,
//! so the rules are here once: an entry that is not what the list holds is
//! refused by its place, and so is a `*`.
//!
//! A host on a list is written once by someone who means it, so it is held
//! to the strict grammar: a name is a host name as DNS writes it, read by
//! `lunarlight_http::HostName`, and an entry a URL parser would also take,
//! such as `bücher.example`, `a_b.example` or `a..b`, is refused rather
//! than read into a name its owner did not write. A host a request is sent
//! to is read as its URL reads it, so the list and a request agree about
//! every spelling the URL parser settles.

use std::collections::BTreeSet;
use std::net::Ipv6Addr;

use lunarlight_http::HostName;
use url::Host;

/// The entries of `listed`, each in the form `form` gives it, or the place
/// of the first that has none, the first being 1.
///
/// An entry is refused by where it stands and not by what it says: one that
/// is not what the list holds may be a whole URL, and a URL may carry a
/// credential.
pub(crate) fn read<S: AsRef<str>>(
    listed: impl IntoIterator<Item = S>,
    form: impl Fn(&str) -> Option<String>,
) -> Result<BTreeSet<String>, usize> {
    listed
        .into_iter()
        .enumerate()
        .map(|(at, given)| entry(given.as_ref(), &form).ok_or(at.saturating_add(1)))
        .collect()
}

/// `given` in the form `form` gives it, where it is an entry of a list.
///
/// A `*` is refused before it is read: a URL's host may hold one, so an
/// entry written as a wildcard would be read as that one odd name, and sit
/// in the list matching nothing while its owner believes it matches many.
pub(crate) fn entry(given: &str, form: impl Fn(&str) -> Option<String>) -> Option<String> {
    if given.contains('*') {
        return None;
    }
    form(given)
}

/// `host`, the host an entry names as it is written, in the form it is
/// matched in: a host name in lower case without the dot of the root, or
/// an address as a URL writes it. Nothing where it is neither.
pub(crate) fn host(host: &str) -> Option<String> {
    match HostName::new(host) {
        Ok(name) => {
            // The grammar takes an A-label as written; a URL decodes it. One
            // that does not decode, or reads as another name, is a name no
            // request reaches, so it is refused rather than listed.
            let folded = name.folded();
            let reached = url_host(&folded)?.to_string();
            (reached == folded).then_some(folded)
        }
        Err(_) => match url_host(host)? {
            Host::Domain(_) => None,
            address => Some(address.to_string()),
        },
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

    fn upper(given: &str) -> Option<String> {
        (!given.is_empty()).then(|| given.to_uppercase())
    }

    #[test]
    fn each_entry_is_read_into_its_form_once() {
        let listed = read(["b", "a", "B"], upper).unwrap();
        assert_eq!(listed.into_iter().collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(read(Vec::<String>::new(), upper), Ok(BTreeSet::new()));
    }

    #[test]
    fn the_first_entry_that_is_none_is_refused_by_its_place() {
        assert_eq!(read(["", "a"], upper), Err(1));
        assert_eq!(read(["a", "b", "", ""], upper), Err(3));
        assert_eq!(read(["a", "*.b"], upper), Err(2));
    }

    #[test]
    fn a_star_is_no_entry_wherever_it_stands() {
        assert_eq!(entry("a", upper).as_deref(), Some("A"));
        for starred in ["*", "*.a", "a.*", "a*b"] {
            assert_eq!(entry(starred, upper), None, "{starred}");
        }
        assert_eq!(entry("", upper), None);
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
        ] {
            assert_eq!(host(written).as_deref(), Some(form), "{written:?}");
        }
        for refused in [
            "",
            "bücher.example",
            "a_b.example",
            "a..b",
            "xn--a.example",
            "api.example:443",
            "[2000::7",
        ] {
            assert_eq!(host(refused), None, "{refused:?}");
        }
    }
}
