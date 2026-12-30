//! Hosts of one label, and which of them a policy lets a request lead to.
//!
//! `db`, `redis` and `localhost` are names of one label. No host on the
//! internet has one: a resolver answers for it from this machine's own list
//! of hosts, from a container network, or by adding the network's search
//! domain behind it, and asking tells whoever listens which internal names
//! were tried. So a policy that lets a request out on the internet alone
//! refuses each of them before anyone is asked, unless it names the host.
//!
//! A host is named because it is the application's own, `db` in a stack of
//! containers or `localhost` in development, so it is let lead where it
//! leads, this network included. That is all it widens: every other host is
//! judged as it was, and a named one is still held to the policy's list of
//! hosts and kept from this host's own addresses.

use std::collections::BTreeSet;

use lunarlight_http::host::unrooted;

use crate::hosts::NotAHost;
use crate::list;

/// The hosts of one label a request may lead to where a policy lets
/// requests out on the internet alone, each by its whole name.
///
/// **A URL anybody else may choose reaches a named host too**, and so does a
/// redirect to it: name only what may be asked by whoever writes the URLs a
/// client sends to, and use a client of its own policy for the rest.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OneLabel(BTreeSet<String>);

impl OneLabel {
    /// No host: every name of one label is refused.
    pub const NONE: Self = Self(BTreeSet::new());

    /// The hosts `listed`, each a host name of one label, such as `db` or
    /// `localhost`. Case does not count, nor does the dot a name may end in.
    ///
    /// # Errors
    ///
    /// Where an entry is no host on its own, as [`Hosts::new`] refuses one,
    /// or has more than one label or is an address, by
    /// [`EntryFault::Labels`]: such a host is judged by where it leads, and
    /// naming it here would let nothing more through.
    ///
    /// [`Hosts::new`]: crate::Hosts::new
    /// [`EntryFault::Labels`]: crate::EntryFault::Labels
    pub fn new<S: AsRef<str>>(listed: impl IntoIterator<Item = S>) -> Result<Self, NotAHost> {
        list::read(listed, list::label)
            .map(Self)
            .map_err(NotAHost::refused)
    }

    /// Every host named, in lower case, in order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    /// Whether `host` is one of those named, in any case and with the dot of
    /// its root or without it.
    #[must_use]
    pub fn names(&self, host: &str) -> bool {
        self.0.contains(&unrooted(host).to_ascii_lowercase())
    }
}

/// Whether `name` is of one label, the dot of its root left out.
pub(crate) fn one_label(name: &str) -> bool {
    !unrooted(name).contains('.')
}

#[cfg(test)]
mod tests {
    use lunarlight_idna::host::Fault;

    use super::*;
    use crate::EntryFault;

    #[test]
    fn a_host_is_named_by_its_whole_name_in_any_case_and_rooted() {
        let named = OneLabel::new(["DB", "localhost.", "db"]).unwrap();
        assert_eq!(named.iter().collect::<Vec<_>>(), ["db", "localhost"]);
        for host in ["db", "Db", "db.", "LOCALHOST"] {
            assert!(named.names(host), "{host}");
        }
        for host in ["d", "db2", "db.internal", "app.localhost", ""] {
            assert!(!named.names(host), "{host}");
        }
    }

    #[test]
    fn none_names_no_host() {
        assert_eq!(OneLabel::NONE, OneLabel::default());
        assert_eq!(OneLabel::new(Vec::<String>::new()), Ok(OneLabel::NONE));
        assert!(!OneLabel::NONE.names("db"));
    }

    #[test]
    fn an_entry_that_is_no_host_of_one_label_is_refused_by_its_place() {
        for (entry, fault, at) in [
            ("api.example", EntryFault::Labels, 3),
            ("192.0.2.7", EntryFault::Labels, 3),
            ("[2001:db8::7]", EntryFault::Labels, 5),
            ("127.1", EntryFault::Address, 0),
            ("db:5432", EntryFault::Name(Fault::Character), 2),
            ("*", EntryFault::Name(Fault::Character), 0),
            ("", EntryFault::Name(Fault::Empty), 0),
        ] {
            let refused = OneLabel::new(["db", entry]).unwrap_err();
            let found = (refused.place(), refused.reason(), refused.at());
            assert_eq!(found, (2, fault, at), "{entry:?}");
        }
    }

    #[test]
    fn a_name_is_of_one_label_whatever_its_root_s_dot() {
        for name in ["db", "db.", "localhost"] {
            assert!(one_label(name), "{name}");
        }
        for name in ["db.internal", "a.b.", "api.example"] {
            assert!(!one_label(name), "{name}");
        }
    }
}
