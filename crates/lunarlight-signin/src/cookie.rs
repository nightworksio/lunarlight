//! The cookies this crate sets and reads back: one name each, and the
//! attributes that keep them to the application's own pages.

use std::time::Duration;

use http::header::{COOKIE, SET_COOKIE};
use http::{HeaderMap, HeaderValue, Response};
use lunarlight_http::cookie::MOST_MAX_AGE;
use lunarlight_http::{SameSite, SetCookie, cookies};
use lunarlight_secret::Secret;

use crate::refused::SignInRefusal;

/// What a request carries under one cookie's name.
pub(crate) enum Presented {
    /// No cookie of the name.
    Absent,
    /// One, and its value.
    One(Secret<String>),
    /// More than one, which cannot be told apart: a cookie of the same
    /// name set for a wider path or a parent domain is sent beside the
    /// application's own, and which is meant is not the request's to say.
    Many,
}

/// The cookie `name` that `headers` carry, read from every `Cookie` header
/// they hold: a client over HTTP/2 may send each cookie in a header of its
/// own.
pub(crate) fn presented(headers: &HeaderMap, name: &str) -> Presented {
    let mut found = Presented::Absent;
    for header in headers.get_all(COOKIE) {
        let Ok(header) = header.to_str() else {
            continue;
        };
        for (named, value) in cookies(header) {
            if named != name {
                continue;
            }
            found = match found {
                Presented::Absent => Presented::One(value),
                Presented::One(_) | Presented::Many => Presented::Many,
            };
        }
    }
    found
}

/// The rules a cookie of this crate is set by: its name, and whether it
/// is sent on a link followed from another site.
///
/// Every cookie is `Secure`, `HttpOnly` and of the path `/`, with no
/// `Domain`, which is what a name that starts with `__Host-` asks of it: a
/// browser then takes it from this host alone, over TLS, and a page's
/// script never reads it. `SameSite` is `Lax` unless the application asks
/// for `Strict`: a cookie of `Lax` is sent on a link followed from another
/// site, which a sign-in that comes back from a provider is, and on no
/// request another site's page sends in the background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Jar {
    name: String,
    same_site: SameSite,
}

impl Jar {
    /// The cookie `name`, sent as `Lax`.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] of `what` where `name` is not a token, which
    /// no cookie can be named.
    pub(crate) fn named(name: &str, what: &'static str) -> Result<Self, SignInRefusal> {
        SetCookie::new(name, Secret::new(String::new()))
            .map(|_| Self {
                name: name.to_owned(),
                same_site: SameSite::Lax,
            })
            .map_err(|_| SignInRefusal::Setting { what })
    }

    /// The cookie `name`, which the crate names and so is known to be a
    /// token, sent as `Lax`.
    pub(crate) fn fixed(name: &'static str) -> Self {
        Self {
            name: name.to_owned(),
            same_site: SameSite::Lax,
        }
    }

    /// It, sent as `Strict`: on no request from another site, a link
    /// followed included.
    pub(crate) const fn strict(mut self) -> Self {
        self.same_site = SameSite::Strict;
        self
    }

    /// Its name.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// What `headers` carry under its name.
    pub(crate) fn presented(&self, headers: &HeaderMap) -> Presented {
        presented(headers, &self.name)
    }

    /// The cookie of `value`, which a browser keeps for `lasts`, at most
    /// the 400 days a browser keeps any cookie for.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] of `what` where `value` holds a byte a
    /// cookie cannot: none that this crate draws does.
    pub(crate) fn issued(
        &self,
        value: Secret<String>,
        lasts: Duration,
        what: &'static str,
    ) -> Result<SetCookie, SignInRefusal> {
        let seconds = u32::try_from(lasts.as_secs())
            .unwrap_or(MOST_MAX_AGE)
            .min(MOST_MAX_AGE);
        SetCookie::new(&self.name, value)
            .and_then(|cookie| cookie.path("/"))
            .map(|cookie| {
                cookie
                    .max_age(seconds)
                    .secure()
                    .http_only()
                    .same_site(self.same_site)
            })
            .map_err(|_| SignInRefusal::Setting { what })
    }

    /// The cookie that takes its name away from a browser: empty, and
    /// lasting no time.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] of `what`, which an empty value never is.
    pub(crate) fn cleared(&self, what: &'static str) -> Result<SetCookie, SignInRefusal> {
        self.issued(Secret::new(String::new()), Duration::ZERO, what)
    }
}

/// `response`, setting `cookie` beside those it sets already: for a cookie
/// that is answered alone, such as the one that takes a sign-in's away
/// (`SignedIn::cleared`), a session's after a
/// sign-out ([`Sessions::sign_out`](crate::Sessions::sign_out)) or a device's
/// page's.
///
/// Its header is marked sensitive, so that a host that logs headers leaves
/// it out.
///
/// # Errors
///
/// [`SignInRefusal::Setting`] where the cookie cannot be written as a header's
/// value, which none this crate makes is.
pub fn set_cookie<B>(response: &mut Response<B>, cookie: &SetCookie) -> Result<(), SignInRefusal> {
    set(response, cookie, "cookie")
}

/// `response`, with `cookie` set in a `Set-Cookie` of its own, marked
/// sensitive so that a host that logs headers leaves it out.
///
/// # Errors
///
/// [`SignInRefusal::Setting`] of `what` where the cookie cannot be written
/// as a header's value: none that this crate makes.
pub(crate) fn set<B>(
    response: &mut Response<B>,
    cookie: &SetCookie,
    what: &'static str,
) -> Result<(), SignInRefusal> {
    let written = cookie.header().expose();
    let mut value = HeaderValue::from_str(&written).map_err(|_| SignInRefusal::Setting { what })?;
    value.set_sensitive(true);
    response.headers_mut().append(SET_COOKIE, value);
    Ok(())
}

#[cfg(test)]
mod tests;
