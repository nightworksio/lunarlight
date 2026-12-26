//! The bearer token a handler takes: the one its request carried, checked
//! by its admission.

use std::ops::Deref;
use std::sync::Arc;

use http::Extensions;
use lunarlight_moth::{Extract, Incoming, Need, Wiring};
use lunarlight_signin::SignInRefusal;

use crate::app::BearerAdmission;
use crate::refused::AuthRefusal;

/// What setting the refusal of a bearer token nothing admitted names.
const UNADMITTED: &str = "admission of bearer tokens";

/// The bearer token a request carries, as [`AppAuth::bearers`] checked it:
/// the `Bearer` of `lunarlight-signin`, with what the token claims.
///
/// A handler takes it as an argument, and a request whose token was not
/// taken, or that carries none, is answered with the refusal in the
/// handler's place.
///
/// [`AppAuth::bearers`]: crate::AppAuth::bearers
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bearer(lunarlight_signin::Bearer);

impl Bearer {
    /// The bearer token admitted beside a request whose `extensions` are
    /// these: for a connection a host holds past the router, whose request
    /// the application admitted as it admits any.
    ///
    /// # Errors
    ///
    /// The refusal of the token the request carried, or of its having
    /// none; and that of a setting where nothing admitted it, as for an
    /// application that admits no bearer token.
    pub fn admitted(extensions: &Extensions) -> Result<Self, AuthRefusal> {
        match extensions.get::<Carried>() {
            Some(Carried(Ok(bearer))) => Ok(Self(bearer.clone())),
            Some(Carried(Err(refused))) => Err(AuthRefusal(refused.clone())),
            None => Err(AuthRefusal(SignInRefusal::Setting { what: UNADMITTED })),
        }
    }
}

/// A bearer token the engine checked, as a policy of the application's is
/// asked for it in a test.
impl From<lunarlight_signin::Bearer> for Bearer {
    fn from(bearer: lunarlight_signin::Bearer) -> Self {
        Self(bearer)
    }
}

impl Deref for Bearer {
    type Target = lunarlight_signin::Bearer;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<C> Extract<C> for Bearer {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        let by = "`AppAuth::bearers`";
        Wiring::of(Need::admission::<BearerAdmission>("a bearer token", by))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, AuthRefusal> {
        Self::admitted(incoming.extensions())
    }
}

/// What a request's bearer token was found to be, put beside the request
/// by its admission.
#[derive(Debug, Clone)]
pub(crate) struct Carried(pub(crate) Result<lunarlight_signin::Bearer, SignInRefusal>);

#[cfg(test)]
mod tests;
