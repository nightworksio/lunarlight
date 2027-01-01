//! The bridge's `secret` module, through the C ABI: a secret held as the
//! library's handle, and lent in a list to each call that takes secrets.

use std::ptr;

use lunarlight_c::secret::{
    LunarlightSecret, LunarlightSecretList, LunarlightSecrets, lunarlight_secret_bound_to,
    lunarlight_secret_expose, lunarlight_secret_free, lunarlight_secret_hosts,
    lunarlight_secret_list_free, lunarlight_secret_list_len, lunarlight_secret_list_secret,
    lunarlight_secret_new, lunarlight_secret_with_expires,
};

use super::{Failure, Owned, bytes, called, text};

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

    /// The secret the library handed over, freed when it is dropped.
    pub fn handed(made: Option<Box<LunarlightSecret>>) -> Self {
        Self(Owned::new(made, lunarlight_secret_free))
    }

    /// Its value, as the library exposes it.
    pub fn expose(&self) -> Vec<u8> {
        let exposed = called(|out, failure| lunarlight_secret_expose(self.0.lent(), out, failure));
        bytes(exposed.unwrap())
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

/// Each secret of the list the library handed over, in its order, as a
/// handle of its own; the list is freed.
pub fn handed_over(made: Option<Box<LunarlightSecretList>>) -> Vec<Secret> {
    let list = Owned::new(made, lunarlight_secret_list_free);
    let len = called(|out, failure| lunarlight_secret_list_len(list.lent(), out, failure)).unwrap();
    (0..len)
        .map(|place| {
            let made = called(|out, failure| {
                lunarlight_secret_list_secret(list.lent(), place, out, failure)
            });
            Secret::handed(made.unwrap())
        })
        .collect()
}

/// An answer that names the secrets it made by their places: its JSON,
/// read from the buffer the library wrote, and its secrets, each a handle
/// of its own taken from the list it wrote beside.
#[cfg(any(feature = "session", feature = "token"))]
pub struct Answer {
    json: String,
    secrets: Vec<Secret>,
}

#[cfg(any(feature = "session", feature = "token"))]
impl Answer {
    pub fn json(&self) -> &str {
        &self.json
    }

    pub fn secrets(&self) -> &[Secret] {
        &self.secrets
    }
}

/// What a call that answers JSON and the secrets it names comes to: both
/// read back, the buffer and the list freed, or the failure it wrote.
#[cfg(any(feature = "session", feature = "token"))]
pub fn made(
    call: impl FnOnce(
        Option<&mut super::Out<lunarlight_c::LunarlightBuffer>>,
        Option<&mut super::Out<Option<Box<LunarlightSecretList>>>>,
        Option<&mut super::Out<lunarlight_c::LunarlightFailure>>,
    ) -> lunarlight_c::LunarlightStatus,
) -> Result<Answer, Failure> {
    let mut list = super::Out::uninit();
    let json = called(|out, failure| call(out, Some(&mut list), failure))?;
    // SAFETY: a call that is done wrote its list beside its JSON.
    let list = unsafe { list.assume_init() };
    Ok(Answer {
        json: super::text(json),
        secrets: handed_over(list),
    })
}
