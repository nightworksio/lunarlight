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
use lunarlight_http::base::origin_of;
use lunarlight_http::percent::decode_text;
use lunarlight_moth::{Extract, Holds, Incoming};
use lunarlight_secret::Secret;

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

/// The check against requests sent by another site: the origins the
/// application's pages are served from, and where a synchronizer token is
/// carried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Csrf {
    origins: Arc<[String]>,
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
        let origins = origins
            .into_iter()
            .map(|origin| {
                origin_of(origin).ok_or(AuthRefusal::Setting {
                    what: "trusted origin",
                })
            })
            .collect::<Result<Vec<String>, AuthRefusal>>()?;
        Ok(Self {
            origins: origins.into(),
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
        if method.is_safe() {
            return Ok(());
        }
        let site = one(headers, &HeaderName::from_static(FETCH_SITE));
        if matches!(site, One::Text("same-origin" | "none")) {
            return Ok(());
        }
        match one(headers, &ORIGIN) {
            One::Text(origin) if self.trusts(origin) => return Ok(()),
            One::Text(_) | One::Many | One::Unreadable => return Err(AuthRefusal::CrossOrigin),
            One::Absent if !matches!(site, One::Absent) => return Err(AuthRefusal::CrossOrigin),
            One::Absent => {}
        }
        let Some(session) = session else {
            return Ok(());
        };
        let presented = match one(headers, &self.header) {
            One::Text(token) => Some(token.to_owned()),
            One::Absent if is_form(headers) => field(body, &self.field),
            One::Absent | One::Many | One::Unreadable => None,
        };
        match presented {
            Some(token) if Secret::new(token) == *session.csrf() => Ok(()),
            _ => Err(AuthRefusal::CsrfToken),
        }
    }

    /// Whether `origin`, as a browser's `Origin` writes it, is one of the
    /// application's.
    fn trusts(&self, origin: &str) -> bool {
        origin_of(origin).is_some_and(|origin| self.origins.contains(&origin))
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
/// field once and every name in it decodes to text: `+` a space, and each
/// escape decoded strictly.
fn field(body: &[u8], name: &str) -> Option<String> {
    let form = std::str::from_utf8(body).ok()?;
    let mut found = None;
    for pair in form.split('&').filter(|pair| !pair.is_empty()) {
        let (written, value) = pair.split_once('=').unwrap_or((pair, ""));
        if decode_text(&written.replace('+', " ")).ok()? != name {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(decode_text(&value.replace('+', " ")).ok()?);
    }
    found
}

/// That a request which changes something was sent by the application's
/// own pages, as [`Csrf::check`] says, by the check the context holds and
/// the session [`Sessions::admit`](crate::Sessions::admit) found.
///
/// A handler that changes something takes it as an argument before any
/// other that reads its body, so that a request another site sent is
/// answered before anything is read of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SameOrigin;

impl<C: Holds<Csrf>> Extract<C> for SameOrigin {
    type Refused = AuthRefusal;

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, AuthRefusal> {
        let session = match incoming.extensions().get::<Admitted>() {
            Some(Admitted(Ok(session))) => Some(session),
            Some(Admitted(Err(_))) | None => None,
        };
        <C as Holds<Csrf>>::part(context)
            .check(incoming.method(), incoming.headers(), incoming.body(), session)
            .map(|()| Self)
    }
}

#[cfg(test)]
mod tests;
