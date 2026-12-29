//! The bridge's `secret` module, through the C ABI: a secret held as the
//! library's handle, and lent in a list to each call that takes secrets.

use std::ptr;

use lunarlight_c::secret::{
    LunarlightSecret, LunarlightSecrets, lunarlight_secret_bound_to, lunarlight_secret_free,
    lunarlight_secret_hosts, lunarlight_secret_new, lunarlight_secret_with_expires,
};

use super::{Failure, Owned, called, text};

/// The hosts the JSON list `hosts` writes, each in the form it is matched
/// in, as a JSON list, or the refusal of the entry that is no host.
pub fn listed(hosts: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the list is lent for the call.
        unsafe { lunarlight_secret_hosts(hosts.as_ptr(), hosts.len(), out, failure) }
    })
    .map(text)
}

/// A secret's value, held as the library's handle.
pub struct Secret(pub Owned<LunarlightSecret>);

impl Secret {
    pub fn new(value: &[u8], name: Option<&str>) -> Self {
        let (name, name_len) = name.map_or((ptr::null(), 0), |name| (name.as_ptr(), name.len()));
        let made = called(|out, failure| {
            // SAFETY: the value and the name are lent for the call.
            unsafe {
                lunarlight_secret_new(value.as_ptr(), value.len(), name, name_len, out, failure)
            }
        });
        Self(Owned::new(made.unwrap(), lunarlight_secret_free))
    }

    #[must_use]
    pub fn with_expires(self, expires: f64) -> Self {
        let made = called(|out, failure| {
            lunarlight_secret_with_expires(self.0.lent(), expires, out, failure)
        });
        Self(Owned::new(made.unwrap(), lunarlight_secret_free))
    }
}

impl Secret {
    pub fn bound_to_listed(self, hosts: &str, plain: bool) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the list is lent for the call.
            unsafe {
                lunarlight_secret_bound_to(
                    self.0.lent(),
                    hosts.as_ptr(),
                    hosts.len(),
                    plain,
                    out,
                    failure,
                )
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_secret_free)))
    }
}

/// The handles of `secrets`, in their order, which a call is lent as a
/// list with [`lent`] for as long as they are held.
pub fn handles(secrets: &[&Secret]) -> Vec<*const LunarlightSecret> {
    let handles = secrets.iter().map(|secret| secret.0.lent());
    handles
        .map(|handle| handle.map_or(ptr::null(), ptr::from_ref))
        .collect()
}

/// `handles`, lent to a call as a list.
pub fn lent(handles: &[*const LunarlightSecret]) -> LunarlightSecrets {
    LunarlightSecrets {
        ptr: handles.as_ptr(),
        len: handles.len(),
    }
}
