//! The access key a handler takes: the one its request carried, as its
//! admission found it in the store, with the scopes the route names.

use std::any::type_name;
use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;
use std::sync::Arc;

use http::Extensions;
use http::request::Parts;
use lunarlight_clock::Clock;
use lunarlight_moth::{Admission, Extract, Incoming, Need, Wiring, mark_admitted};
use lunarlight_signin::{AccessKeys, SignInRefusal, is_scope};
use lunarlight_store::{Current, Kv};

use crate::app::Ports;
use crate::policy::Asker;
use crate::refused::AuthRefusal;
use crate::scopes::Scopes;

/// What setting the refusal of an access key nothing admitted names.
const UNADMITTED: &str = "admission of access keys";

/// The access key a request carries, as [`AppAuth::access_keys`] found it,
/// with every scope `S` names: the `AccessKey` of `lunarlight-signin`, with
/// whose it is, its name and its scopes, and never the key itself.
///
/// A handler takes it as an argument. A request with no key, or with one
/// that is not taken, is answered `401` in the handler's place, and one
/// whose key lacks a scope `403` `insufficient_scope`, each with its
/// `Bearer` challenge (RFC 6750). With no `S` it is any key of the
/// application's, whatever its scopes.
///
/// ```
/// use std::sync::Arc;
///
/// use lunarlight_moth::App;
/// use lunarlight_moth_auth::{AccessKey, AppAuth, Scopes};
/// use lunarlight_signin::{AccessKeys, Sessions};
/// use lunarlight_testkit::{FakeKv, StoppedClock};
///
/// /// What writing a note needs.
/// struct Writes;
///
/// impl Scopes for Writes {
///     const SCOPES: &[&str] = &["notes:write"];
/// }
///
/// async fn write(key: AccessKey<Writes>) -> String {
///     format!("written for {}", key.subject())
/// }
///
/// let (kv, clock) = (Arc::new(FakeKv::default()), StoppedClock::default());
/// let keys = AccessKeys::new("acme", Sessions::new())?;
/// let app = App::new(()).access_keys(keys, kv, clock).post("/notes", write)?;
/// # drop(app);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// [`AppAuth::access_keys`]: crate::AppAuth::access_keys
pub struct AccessKey<S = ()> {
    key: lunarlight_signin::AccessKey,
    scopes: PhantomData<fn() -> S>,
}

impl<S: Scopes> AccessKey<S> {
    /// The access key admitted beside a request whose `extensions` are
    /// these: for a connection a host holds past the router, whose request
    /// the application admitted as it admits any.
    ///
    /// # Errors
    ///
    /// The refusal of the key the request carried, of its having none, or
    /// of its lacking a scope; and that of a setting where nothing admitted
    /// it, as for an application that admits no access key.
    pub fn admitted(extensions: &Extensions) -> Result<Self, AuthRefusal> {
        let Some(Keyed(found)) = extensions.get::<Keyed>() else {
            return Err(AuthRefusal(SignInRefusal::Setting { what: UNADMITTED }));
        };
        let key = found.clone().map_err(|refused| match refused {
            // The admission does not know the route, whose scopes tell
            // whoever sent no key what to ask one with.
            SignInRefusal::NoBearer { .. } => SignInRefusal::NoBearer { needs: S::SCOPES },
            refused => refused,
        })?;
        key.granted(S::SCOPES)?;
        Ok(Self {
            key,
            scopes: PhantomData,
        })
    }
}

/// An access key the engine found, as a policy of the application's is
/// asked for it in a test.
impl From<lunarlight_signin::AccessKey> for AccessKey {
    fn from(key: lunarlight_signin::AccessKey) -> Self {
        Self {
            key,
            scopes: PhantomData,
        }
    }
}

impl<S> Deref for AccessKey<S> {
    type Target = lunarlight_signin::AccessKey;

    fn deref(&self) -> &Self::Target {
        &self.key
    }
}

/// Whatever its scopes are, the same key.
impl<S> Clone for AccessKey<S> {
    fn clone(&self) -> Self {
        Self {
            key: self.key.clone(),
            scopes: PhantomData,
        }
    }
}

/// As the engine's shows itself, which holds no key.
impl<S> fmt::Debug for AccessKey<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.key, f)
    }
}

impl<C, S: Scopes> Extract<C> for AccessKey<S> {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        let by = "`AppAuth::access_keys`";
        let wiring = Wiring::of(Need::admission::<KeyAdmission>("an access key", by));
        if S::SCOPES.iter().all(|scope| is_scope(scope)) {
            return wiring;
        }
        // A scope no key could be given would refuse every request.
        let scopes = type_name::<S>();
        wiring.and(Wiring::of(Need::fault(format!(
            "an access key with the scopes of `{scopes}`, one of which is no scope"
        ))))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, AuthRefusal> {
        Self::admitted(incoming.extensions())
    }
}

impl<S: Scopes> Asker for AccessKey<S> {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        <Self as Extract<()>>::wiring()
    }

    fn asking(extensions: &Extensions) -> Result<Self, AuthRefusal> {
        Self::admitted(extensions)
    }
}

/// What a request's access key was found to be, put beside the request by
/// its admission.
#[derive(Debug, Clone)]
struct Keyed(Result<lunarlight_signin::AccessKey, SignInRefusal>);

/// The admission of access keys, of one type whatever its ports, as the
/// admission of bearer tokens is.
pub(crate) struct KeyAdmission {
    keys: AccessKeys,
    ports: Ports,
}

impl KeyAdmission {
    /// The admission of the keys `keys` keeps in `kv`, by `clock`.
    pub(crate) fn new<K, T>(keys: AccessKeys, kv: K, clock: T) -> Self
    where
        K: Kv + Current + Send + 'static,
        T: Clock + Send + 'static,
    {
        Self {
            keys,
            ports: Ports::new(kv, clock),
        }
    }
}

impl Admission for KeyAdmission {
    async fn admit(&self, request: &mut Parts) {
        let (kv, clock) = (&self.ports.kv, &*self.ports.clock);
        let found = self.keys.check(kv, clock, &request.headers).await;
        // What is answered to a key is its holder's alone.
        if found.is_ok() {
            mark_admitted(request);
        }
        request.extensions.insert(Keyed(found));
    }
}

#[cfg(test)]
mod tests;
