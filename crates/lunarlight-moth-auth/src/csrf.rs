//! That a request which changes something was sent by the application's own
//! pages, as an argument a handler takes.

use std::convert::Infallible;
use std::sync::Arc;

use lunarlight_moth::{Extract, Holds, Incoming, Need, Wiring};
use lunarlight_signin::{Csrf, SignInRefusal};

use crate::refused::AuthRefusal;
use crate::session::Session;

/// What the log says where a route takes [`SameOrigin`] or
/// [`SameOriginHeader`] and does not say so.
const UNNAMED: &str = "nobody looked for the session of the request, so nobody can tell whether it is forged: the extractor that hands it to `SameOrigin` or `SameOriginHeader` says that one's wiring";

/// What a route that changes something with a session takes beside it: a
/// check that its request was not forged, or the word that it goes without.
pub(crate) struct Checked;

impl Checked {
    /// What a [`Session`] asks of a route whose method changes something.
    pub(crate) fn need() -> Need {
        Need::given::<Self>(
            "a check that its request was not forged",
            "`SameOrigin`, `SameOriginHeader` or `Unchecked`",
        )
    }
}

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
///
/// An extractor of the application's that hands its request to this one says
/// this one's wiring, `<SameOrigin as Extract<C>>::wiring()`. Where it does
/// not, nobody looks for the session, and each request of the route that
/// changes something is refused as one without its session's token (403), as
/// nobody can tell whether it lacks one. The log says why.
///
/// A route that changes something and takes a [`Session`], a
/// [`MaybeSession`](crate::MaybeSession) or a policy asked of one takes this,
/// [`SameOriginHeader`] or [`Unchecked`]; an application one of whose routes
/// takes none of them does not start, refused `unwired`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SameOrigin;

impl<C: Holds<Csrf>> Extract<C> for SameOrigin {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        let whole = Wiring::whole_body_or("a CSRF field", "`SameOriginHeader`");
        let wiring = whole.and(Wiring::where_given(Session::need()));
        wiring.meeting::<Checked>()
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
/// page sends the upload with a script, which sets the header. An extractor
/// that hands its request to this one says this one's wiring, as with
/// [`SameOrigin`].
///
/// ```
/// use lunarlight_moth::{BodyError, BodyStream};
/// use lunarlight_moth_auth::{SameOriginHeader, Session};
///
/// async fn kept(
///     _: SameOriginHeader,
///     session: Session,
///     mut photo: BodyStream,
/// ) -> Result<String, BodyError> {
///     while photo.piece().await?.is_some() {}
///     Ok(format!("{} sent {} bytes", session.subject(), photo.read()))
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SameOriginHeader;

impl<C: Holds<Csrf>> Extract<C> for SameOriginHeader {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        Wiring::where_given(Session::need()).meeting::<Checked>()
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, AuthRefusal> {
        checked(incoming, context, &[])?;
        Ok(Self)
    }
}

/// That a route which changes something with a session checks nothing of
/// where its request came from, on purpose: written at the route, so that
/// whoever reads it sees the choice.
///
/// A browser sends a session's cookie with a request another site's page
/// makes, wherever its `SameSite` does not hold it back: from a sibling
/// subdomain, an older browser, or a cookie set `SameSite=None`. So a route
/// whose method changes something and that takes a [`Session`] takes
/// [`SameOrigin`] or [`SameOriginHeader`] beside it, and the application
/// does not start where one takes neither. A route that is guarded another
/// way, by a check of its own that no page of another site can pass, takes
/// this in their place.
///
/// ```
/// use lunarlight_moth::App;
/// use lunarlight_moth_auth::{AppAuth, Session, Unchecked};
/// use lunarlight_signin::Sessions;
/// use lunarlight_testkit::{FakeKv, StoppedClock};
/// use std::sync::Arc;
///
/// async fn ping(_: Unchecked, session: Session) -> String {
///     session.subject().to_owned()
/// }
///
/// let app = App::new(())
///     .sessions(Sessions::new(), Arc::new(FakeKv::default()), StoppedClock::default())?
///     .post("/ping", ping)?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unchecked;

impl<C> Extract<C> for Unchecked {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing().meeting::<Checked>()
    }

    fn extract(_: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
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
    let extensions = incoming.extensions();
    let session = Session::admitted(extensions).ok();
    let csrf = <C as Holds<Csrf>>::part(context);
    csrf.check(
        incoming.method(),
        incoming.headers(),
        body,
        session.as_deref(),
    )?;
    if Session::need().is_unasked(extensions) && !incoming.method().is_safe() {
        incoming.logger().error(UNNAMED);
        return Err(SignInRefusal::CsrfToken.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
