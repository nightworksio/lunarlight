//! A secret as a resource, and the hosts one is bound to.

use std::rc::Rc;

use lunarlight_bridge::{Failure, secret};

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::secret::{
    Bound, Guest, GuestSecret, NotAHost, Secret, SecretBorrow,
};
use crate::bindings::exports::nightworksio::lunarlight::time::{Instant, NoInstant};
use crate::crossing::{self, number, quiet, text};

/// A secret's value, held once whoever it is lent to, and wiped when the
/// last lets go of it.
pub struct Held(pub(crate) Rc<secret::Secret>);

impl GuestSecret for Held {
    fn new(value: Vec<u8>, name: Option<String>) -> Self {
        quiet();
        Self(Rc::new(match String::from_utf8(value) {
            // The bytes the host wrote become the value, with no copy left.
            Ok(text) => secret::Secret::of_text(text, name.as_deref()),
            Err(bytes) => {
                // What is no text is copied, and the bytes the host wrote are
                // held as a secret too, which wipes them.
                let bytes = zeroize::Zeroizing::new(bytes.into_bytes());
                secret::Secret::new(&bytes, name.as_deref())
            }
        }))
    }

    fn of_text(value: String, name: Option<String>) -> Secret {
        quiet();
        Secret::new(Self(Rc::new(secret::Secret::of_text(
            value,
            name.as_deref(),
        ))))
    }

    fn with_expires(&self, expires: Instant) -> Result<Secret, NoInstant> {
        let secret = secret::Secret::clone(&self.0);
        let expires = crossing::instant(expires)?;
        Ok(Secret::new(Self(Rc::new(secret.with_expires(expires)))))
    }

    fn bound_to(&self, hosts: Vec<String>, plain: bool) -> Result<Secret, NotAHost> {
        let bound = secret::Secret::clone(&self.0).bound_to(&hosts, plain)?;
        Ok(Secret::new(Self(Rc::new(bound))))
    }

    fn bound(&self) -> Option<Bound> {
        let (hosts, plain) = self.0.bound()?;
        Some(Bound { hosts, plain })
    }

    fn name(&self) -> Option<String> {
        self.0.name().map(str::to_owned)
    }

    fn redacted(&self) -> String {
        self.0.redacted()
    }

    fn same(&self, other: SecretBorrow<'_>) -> bool {
        self.0.same(&other.get::<Self>().0)
    }
}

impl Held {
    /// The value, for the code that sends it and nothing else: a copy, which
    /// the export of `secret.expose` in `lunarlight-wit-component` hands the
    /// host and writes zeros over once the host has read it.
    #[doc(hidden)]
    #[must_use]
    pub fn exposed(&self) -> Box<[u8]> {
        quiet();
        Box::from(self.0.expose())
    }
}

impl From<Failure> for NotAHost {
    fn from(failure: Failure) -> Self {
        Self {
            place: number(&failure, "place").unwrap_or_default(),
            reason: text(&failure, "reason").unwrap_or_default(),
            at: number(&failure, "at").unwrap_or_default(),
            message: failure.message,
        }
    }
}

impl From<Failure> for NoInstant {
    fn from(failure: Failure) -> Self {
        Self {
            message: failure.message,
        }
    }
}

impl Guest for Component {
    type Secret = Held;

    fn hosts(hosts: Vec<String>) -> Result<Vec<String>, NotAHost> {
        quiet();
        Ok(secret::hosts(&hosts)?)
    }

    fn host(text: String) -> Option<String> {
        quiet();
        secret::host(&text)
    }
}
