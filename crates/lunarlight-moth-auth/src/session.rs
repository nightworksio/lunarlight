//! The session a handler takes: the one its request carried, as its
//! admission found it in the store or in its cookie.

use std::convert::Infallible;
use std::ops::Deref;
use std::sync::Arc;

use http::Extensions;
use lunarlight_moth::{Extract, Incoming, Need, Wiring};
use lunarlight_signin::SignInRefusal;

use crate::app::SessionAdmission;
use crate::csrf::Checked;
use crate::refused::AuthRefusal;

/// What setting the refusal of a session nothing admitted names.
const UNADMITTED: &str = "admission of sessions";

/// The session a request carries, as [`AppAuth::sessions`] or
/// [`AppAuth::irrevocable_sessions`] found it: the `Session` of
/// `lunarlight-signin`, which it stands for wherever one is read or handed to
/// the engine.
///
/// A handler takes it as an argument; a request that carries none, or one
/// whose cookie was refused, is answered with the refusal in the handler's
/// place, as one of an application that admits no session is.
///
/// A browser sends its cookie with a request another site's page makes, so
/// a route whose method changes something takes
/// [`SameOrigin`](crate::SameOrigin),
/// [`SameOriginHeader`](crate::SameOriginHeader) or
/// [`Unchecked`](crate::Unchecked) beside it: an application one of whose
/// routes takes none of them does not start.
///
/// [`AppAuth::sessions`]: crate::AppAuth::sessions
/// [`AppAuth::irrevocable_sessions`]: crate::AppAuth::irrevocable_sessions
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session(lunarlight_signin::Session);

impl Session {
    /// What a handler that takes one asks of its application.
    pub(crate) fn need() -> Need {
        Need::admission::<SessionAdmission>("a session", "`AppAuth::sessions`")
    }

    /// The session admitted beside a request whose `extensions` are
    /// these: for a connection a host holds past the router, whose request
    /// the application admitted as it admits any.
    ///
    /// # Errors
    ///
    /// The refusal of the cookie the request carried, or of its having
    /// none; and that of a setting where nothing admitted it, as for an
    /// application that admits no session.
    pub fn admitted(extensions: &Extensions) -> Result<Self, AuthRefusal> {
        let Some(Admitted(found)) = extensions.get::<Admitted>() else {
            return Err(AuthRefusal(SignInRefusal::Setting { what: UNADMITTED }));
        };
        found.clone().map(Self).map_err(AuthRefusal)
    }
}

/// A session the engine began, as a policy of the application's is asked
/// for it in a test.
impl From<lunarlight_signin::Session> for Session {
    fn from(session: lunarlight_signin::Session) -> Self {
        Self(session)
    }
}

impl Deref for Session {
    type Target = lunarlight_signin::Session;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<C> Extract<C> for Session {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        Wiring::of(Self::need()).and(Wiring::changing(Checked::need()))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, AuthRefusal> {
        Self::admitted(incoming.extensions())
    }
}

/// The session a request carries, where it carries one that stands: for a
/// page anyone may see, which shows more to whoever is signed in. A
/// cookie that names no session is no session here.
///
/// An application that admits no session has none to show more to, so one
/// of its routes that takes this is refused as one that takes a
/// [`Session`] is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaybeSession(pub Option<Session>);

impl<C> Extract<C> for MaybeSession {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        <Session as Extract<C>>::wiring()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(Self(Session::admitted(incoming.extensions()).ok()))
    }
}

/// What a request's session's cookie was found to name, put beside the
/// request by its admission: the session, or the refusal of the cookie it
/// carries, that of no session where it carries none. So a request with
/// nothing beside it was never admitted, which is the application's
/// setting and not the request's fault.
#[derive(Debug, Clone)]
pub(crate) struct Admitted(pub(crate) Result<lunarlight_signin::Session, SignInRefusal>);

#[cfg(test)]
mod tests;
