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
/// is checked all the same. Where it admits them, the session is found for
/// a route that takes this alone too, so that its token is checked.
///
/// It looks for the token in a form's field as well, so it reads the body
/// whole: a handler that reads its body piece by piece takes
/// [`SameOriginHeader`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SameOrigin;

impl<C: Holds<Csrf>> Extract<C> for SameOrigin {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        let whole = Wiring::whole_body_or("a CSRF field", "`SameOriginHeader`");
        whole.and(Wiring::where_given(Session::need()))
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, AuthRefusal> {
        checked(incoming, context, incoming.body())?;
        Ok(Self)
    }
}

/// The same as [`SameOrigin`], told by the request's head alone: for a
/// handler that reads its body piece by piece, as a
/// [`BodyStream`](lunarlight_moth::BodyStream), such as one that takes a
/// person's upload.
///
/// What a browser says of where a request came from is checked as
/// [`Csrf::check`] says, and a request that says nothing of it carries its
/// session's token in the header. A token in a form's field is not looked
/// for, and such a request is refused before a byte of its body is read: a
/// page sends the upload with a script, which sets the header.
///
/// ```
/// use lunarlight_moth::{BodyFault, BodyStream};
/// use lunarlight_moth_auth::{SameOriginHeader, Session};
///
/// async fn kept(
///     _: SameOriginHeader,
///     session: Session,
///     mut photo: BodyStream,
/// ) -> Result<String, BodyFault> {
///     while photo.piece().await?.is_some() {}
///     Ok(format!("{} sent {} bytes", session.subject(), photo.read()))
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SameOriginHeader;

impl<C: Holds<Csrf>> Extract<C> for SameOriginHeader {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        Wiring::where_given(Session::need())
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, AuthRefusal> {
        checked(incoming, context, &[])?;
        Ok(Self)
    }
}

/// Whether the application's own pages sent `incoming`, a form's token looked
/// for in `body`.
fn checked<C: Holds<Csrf>>(
    incoming: &Incoming,
    context: &Arc<C>,
    body: &[u8],
) -> Result<(), AuthRefusal> {
    let session = Session::admitted(incoming.extensions()).ok();
    let csrf = <C as Holds<Csrf>>::part(context);
    csrf.check(
        incoming.method(),
        incoming.headers(),
        body,
        session.as_deref(),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
