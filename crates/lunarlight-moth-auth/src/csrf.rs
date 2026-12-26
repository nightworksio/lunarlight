//! That a request which changes something was sent by the application's own
//! pages, as an argument a handler takes.

use std::sync::Arc;

use lunarlight_moth::{Extract, Holds, Incoming, Wiring};
use lunarlight_signin::Csrf;

use crate::refused::AuthRefusal;
use crate::session::Session;

/// That a request which changes something was sent by the application's
/// own pages, as [`Csrf::check`] says, by the check the context holds and
/// the session [`AppAuth::sessions`](crate::AppAuth::sessions) found.
///
/// A handler that changes something takes it as an argument before any
/// other that reads its body, so that a request another site sent is
/// answered before anything is read of it.
///
/// Where the application admits no session there is none to forge a request
/// of, so it needs none: what a browser says of where a request came from
/// is checked all the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SameOrigin;

impl<C: Holds<Csrf>> Extract<C> for SameOrigin {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        Wiring::whole_body("a CSRF field")
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, AuthRefusal> {
        let session = Session::admitted(incoming.extensions()).ok();
        <C as Holds<Csrf>>::part(context).check(
            incoming.method(),
            incoming.headers(),
            incoming.body(),
            session.as_deref(),
        )?;
        Ok(Self)
    }
}

#[cfg(test)]
mod tests;
