//! The check that a request which changes something was sent by the
//! application's own pages, and not by another site's in the person's
//! browser.
//!
//! A browser sends a session's cookie with every request to the
//! application, whichever page sent it, so a cookie alone says nothing of
//! who asked. What a browser says of where a request was sent from is
//! asked first: its `Sec-Fetch-Site`, which every browser in use sends and
//! no page can set, and its `Origin`. Only a request that carries neither,
//! from a browser too old to send them or from a client that is not a
//! browser, is held to the synchronizer token its session's forms carry.
//! A request with no session's cookie carries nothing another site could
//! use, and is let through: whatever else it carries, such as a bearer
//! token, no page sends on its own.

use std::sync::Arc;

use http::header::{CONTENT_TYPE, ORIGIN};
use http::{HeaderMap, HeaderName, Method};
use lunarlight_http::form::{Form, Limits as FormLimits};
use lunarlight_http::percent::decode_text;
use lunarlight_moth::{Extract, Holds, Incoming, Wiring};
use lunarlight_secret::Secret;
use lunarlight_session::{Carried, CrossSite, Sent};

use crate::refused::AuthRefusal;
use crate::session::{Admitted, Session};

/// The form field a synchronizer token is carried in unless the
/// application names another.
pub const CSRF_FIELD: &str = "_csrf";

/// The header a page's script carries a synchronizer token in unless the
/// application names another.
pub const CSRF_HEADER: &str = "x-csrf-token";

/// The header a browser says where a request was sent from in, relative
/// to the application's origin.
const FETCH_SITE: &str = "sec-fetch-site";

/// The media type of a form a browser posts.
const FORM: &str = "application/x-www-form-urlencoded";

/// The check against requests sent by another site: `session`'s
/// [`CrossSite`] over the origins the application's pages are served from,
/// and where a synchronizer token is carried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Csrf {
    site: CrossSite,
    field: String,
    header: HeaderName,
}

impl Csrf {
    /// The check for an application whose pages are served from
    /// `origins`, each such as `https://notes.example`: a request whose
    /// `Origin` is one of them is its own, from another of its hosts as
    /// much as from the one it is sent to.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Setting`] where one of `origins` is no URL of
    /// `https` or `http` with a host, which no browser's `Origin` names.
    pub fn new<'o>(origins: impl IntoIterator<Item = &'o str>) -> Result<Self, AuthRefusal> {
        let site = CrossSite::new(origins).map_err(|_| AuthRefusal::Setting {
            what: "trusted origin",
        })?;
        Ok(Self {
            site,
            field: CSRF_FIELD.to_owned(),
            header: HeaderName::from_static(CSRF_HEADER),
        })
    }

    /// The check, reading a form's synchronizer token from the field
    /// `name`.
    #[must_use]
    pub fn field(self, name: &str) -> Self {
        Self {
            field: name.to_owned(),
            ..self
        }
    }

    /// The check, reading a script's synchronizer token from the header
    /// `name`.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Setting`] where `name` is no header's name.
    pub fn header(self, name: &str) -> Result<Self, AuthRefusal> {
        let header = HeaderName::try_from(name).map_err(|_| AuthRefusal::Setting {
            what: "synchronizer token's header",
        })?;
        Ok(Self { header, ..self })
    }

    /// Whether a request of `method` with `headers` and `body`, carrying
    /// `session` where it carries one, may change something.
    ///
    /// A request of a safe method, `GET`, `HEAD`, `OPTIONS` or `TRACE`,
    /// changes nothing and is let through. Of any other:
    ///
    /// 1. a `Sec-Fetch-Site` of `same-origin`, or of `none`, a request the
    ///    person made by typing or by a bookmark, is let through;
    /// 2. one of anything else, and an `Origin`, are let through where
    ///    the `Origin` is one of the application's, and refused where it
    ///    is not, `null` among them;
    /// 3. a request that says neither is let through where it carries no
    ///    session, and else where it carries its session's synchronizer
    ///    token, in the header or, in a form, in the field.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::CrossOrigin`] where the browser says another site
    /// sent the request, and [`AuthRefusal::CsrfToken`] where a request
    /// that says nothing of where it was sent from carries no token of its
    /// session's, or another.
    pub fn check(
        &self,
        method: &Method,
        headers: &HeaderMap,
        body: &[u8],
        session: Option<&Session>,
    ) -> Result<(), AuthRefusal> {
        let site = carried(headers, &HeaderName::from_static(FETCH_SITE));
        match self
            .site
            .sent(method.as_str(), site, carried(headers, &ORIGIN))
        {
            Sent::Own => return Ok(()),
            Sent::Elsewhere => return Err(AuthRefusal::CrossOrigin),
            Sent::Unsaid => {}
        }
        let Some(session) = session else {
            return Ok(());
        };
        let presented = match one(headers, &self.header) {
            One::Text(token) => Some(Secret::new(token.to_owned())),
            One::Absent if is_form(headers) => field(body, &self.field),
            One::Absent | One::Many | One::Unreadable => None,
        };
        let presented = presented.as_ref().map(|token| token.expose().as_str());
        if session.csrf().form(presented).holds() {
            Ok(())
        } else {
            Err(AuthRefusal::CsrfToken)
        }
    }
}

/// What a request carries of a header that is sent once.
enum One<'h> {
    /// No such header.
    Absent,
    /// One, of this text.
    Text(&'h str),
    /// One whose value is not ASCII, which no browser writes.
    Unreadable,
    /// More than one, which a browser never sends.
    Many,
}

/// What `headers` carry of `name`.
fn one<'h>(headers: &'h HeaderMap, name: &HeaderName) -> One<'h> {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (None, _) => One::Absent,
        (Some(_), Some(_)) => One::Many,
        (Some(value), None) => value.to_str().map_or(One::Unreadable, One::Text),
    }
}

/// What `headers` carry of `name`, as the cross-site check reads it.
fn carried<'h>(headers: &'h HeaderMap, name: &HeaderName) -> Carried<'h> {
    match one(headers, name) {
        One::Absent => Carried::Absent,
        One::Text(text) => Carried::One(text),
        One::Unreadable => Carried::Unread,
        One::Many => Carried::Many,
    }
}

/// Whether `headers` say the body is a form a browser posts.
fn is_form(headers: &HeaderMap) -> bool {
    match one(headers, &CONTENT_TYPE) {
        One::Text(media) => media
            .split(';')
            .next()
            .is_some_and(|essence| essence.trim().eq_ignore_ascii_case(FORM)),
        One::Absent | One::Many | One::Unreadable => false,
    }
}

/// The value of the field `name` of the form `body`, where it holds that
/// field once, read as the core reads a query: each escape is decoded
/// strictly first, as `Form` reads one that is no UTF-8 as U+FFFD, and
/// then `Form` reads it.
fn field(body: &[u8], name: &str) -> Option<Secret<String>> {
    let written = std::str::from_utf8(body).ok()?;
    decode_text(&written.replace('+', " ")).ok()?;
    let form = Form::read(body, FormLimits::new()).ok()?;
    form.get(name).ok().flatten().cloned()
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
/// is checked all the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SameOrigin;

impl<C: Holds<Csrf>> Extract<C> for SameOrigin {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, AuthRefusal> {
        let session = match incoming.extensions().get::<Admitted>() {
            Some(Admitted(Ok(session))) => Some(session),
            Some(Admitted(Err(_))) | None => None,
        };
        <C as Holds<Csrf>>::part(context)
            .check(
                incoming.method(),
                incoming.headers(),
                incoming.body(),
                session,
            )
            .map(|()| Self)
    }
}

#[cfg(test)]
mod tests;
