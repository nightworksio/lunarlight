//! `Lunarlight\Egress\Inward` and `InwardKind`: why a policy does not let a
//! dial be made. It says the kind of place the host leads to, and never the
//! internal address, this host's own, or the host that is not listed: who
//! chose the host may be shown the message, and would learn the network's
//! layout from it one name at a time.

use ext_php_rs::exception::PhpException;
use ext_php_rs::types::Zval;
use lunarlight_egress::outward;

use crate::entries::runtime_exception;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::refusal::{Refusal as _, kinds, refusal};
use crate::secret::Misdirected;
use crate::thrown::{Made, thrown_by_factories};

kinds!(
    /// Why a host is not one to reach.
    InwardKind = "Lunarlight\\Egress\\InwardKind", default Nameless, [
        /// What names it names no host, or one with an empty label.
        Nameless = "Nameless": "nameless",
        /// What names it names a user, whose credential belongs in a header.
        Addressed = "Addressed": "addressed",
        /// Its name could not be looked up, which may pass.
        Unresolved = "Unresolved": "unresolved",
        /// Its name stands for no address, or for none it is held to.
        Nowhere = "Nowhere": "nowhere",
        /// It stands for an address that is not out on the internet.
        Internal = "Internal": "internal",
        /// It is a special-use name, which leads nowhere on the internet.
        SpecialUse = "SpecialUse": "special_use",
        /// It is a name of one label the policy does not name.
        OneLabel = "OneLabel": "one_label",
        /// It is not one the policy lists.
        Unlisted = "Unlisted": "unlisted",
        /// A secret would be sent there in the clear.
        Cleartext = "Cleartext": "cleartext",
        /// It stands for one of this host's own addresses.
        Own = "Own": "own",
        /// A secret that would be sent there is bound to other hosts, or
        /// may not go in the clear.
        Misdirected = "Misdirected": "misdirected",
    ]
);

refusal!(
    /// A dial the policy does not let be made: why, and never the address
    /// its host stands for.
    Inward = "Lunarlight\\Egress\\Inward" extends runtime_exception "\\RuntimeException",
    told outward::InwardError, reason InwardKind, with {
        /// The bound secret the dial would have taken where it may not go,
        /// and the host, or `null` for every other reason.
        pub fn misdirected(&self) -> Option<Misdirected> {
            match &self.refusal {
                Some(outward::InwardError::Misdirected(refused)) => {
                    Some(Misdirected::of(refused.clone()))
                }
                _ => None,
            }
        }
    }
);

impl Inward {
    /// The crate's refusal `why`, to be thrown, with `previous` before it:
    /// what a lookup threw.
    pub(super) fn after(why: outward::InwardError, previous: Option<Zval>) -> PhpException {
        let unknown = why.kind();
        Self::made(why)
            .map(|made| Made { previous, ..made }.thrown())
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}
