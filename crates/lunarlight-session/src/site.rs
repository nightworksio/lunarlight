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
//! A request with no session carries nothing another site could use, and
//! is let through: whatever else it carries, such as a bearer token, no
//! page sends on its own.

use std::fmt;
use std::sync::Arc;

use lunarlight_http::base::origin_of;
use lunarlight_secret::{REDACTED, Secret};

use crate::error::{Error, Kind};

/// The methods that change nothing, and are let through whoever sent them.
pub const SAFE_METHODS: [&str; 4] = ["GET", "HEAD", "OPTIONS", "TRACE"];

/// What a request carries of a header that is sent once, as the caller read
/// it from the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carried<'h> {
    /// No such header.
    Absent,
    /// One, of this text.
    One(&'h str),
    /// One whose value is no text, which no browser writes.
    Unread,
    /// More than one, which a browser never sends.
    Many,
}

impl<'h> Carried<'h> {
    /// What a request carries of a header whose values are `values`, in the
    /// order they came: none, one or more.
    pub fn of(values: impl IntoIterator<Item = &'h str>) -> Self {
        let mut values = values.into_iter();
        match (values.next(), values.next()) {
            (None, _) => Self::Absent,
            (Some(value), None) => Self::One(value),
            (Some(_), Some(_)) => Self::Many,
        }
    }

    /// The text it carries, where it carries one that a browser writes:
    /// visible ASCII and tabs alone. Another is as good as none of the
    /// browser's.
    fn text(self) -> Option<&'h str> {
        match self {
            Self::One(text) if text.bytes().all(written) => Some(text),
            Self::Absent | Self::One(_) | Self::Unread | Self::Many => None,
        }
    }
}

/// Whether `byte` is one a header's value is written in as text.
const fn written(byte: u8) -> bool {
    byte == b'\t' || (byte >= 0x20 && byte < 0x7f)
}

/// Where a request was sent from, as the browser says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sent {
    /// From the application's own pages, by a person's own hand, or by a
    /// safe method, which changes nothing.
    Own,
    /// From another site's page.
    Elsewhere,
    /// The browser says neither, so the session's form token decides.
    Unsaid,
}

impl Sent {
    /// Its name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Own => "own",
            Self::Elsewhere => "elsewhere",
            Self::Unsaid => "unsaid",
        }
    }
}

/// The synchronizer token of the session a request carries, and the one
/// the request carried back, in its form's field or its script's header.
///
/// Its `Debug` writes the redaction of each, and whether the request
/// carried one: what was carried back is the token itself where it holds.
#[derive(Clone, Copy)]
pub struct Form<'a> {
    expected: &'a Secret<String>,
    presented: Option<&'a str>,
}

impl<'a> Form<'a> {
    /// The session's token `expected`, and the one the request carried,
    /// where it carried one.
    #[must_use]
    pub const fn new(expected: &'a Secret<String>, presented: Option<&'a str>) -> Self {
        Self {
            expected,
            presented,
        }
    }

    /// Whether the request carried back its session's token, compared
    /// whatever the first difference.
    ///
    /// An empty token is none: a session kept without one, or with one
    /// read back as nothing, is held by no request, rather than by every
    /// request that carries an empty field.
    #[must_use]
    pub fn holds(&self) -> bool {
        let expected = self.expected.expose();
        !expected.is_empty()
            && self.presented.is_some_and(|presented| {
                lunarlight_secret::same(expected.as_bytes(), presented.as_bytes())
            })
    }
}

/// The redaction of each token, and whether the request carried one.
impl fmt::Debug for Form<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Form")
            .field("expected", self.expected)
            .field("presented", &self.presented.map(|_| Withheld))
            .finish()
    }
}

/// What a `Debug` writes in place of a token carried as plain text.
struct Withheld;

impl fmt::Debug for Withheld {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

/// The check against requests sent by another site: the origins the
/// application's pages are served from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossSite {
    origins: Arc<[String]>,
}

impl CrossSite {
    /// The check for an application whose pages are served from `origins`,
    /// each such as `https://notes.example`: a request whose `Origin` is one
    /// of them is its own, from another of its hosts as much as from the one
    /// it is sent to.
    ///
    /// # Errors
    ///
    /// [`Kind::BadOrigin`] where one of `origins` is no URL of `https` or
    /// `http` with a host, which no browser's `Origin` names.
    pub fn new<'o>(origins: impl IntoIterator<Item = &'o str>) -> Result<Self, Error> {
        let origins = origins
            .into_iter()
            .map(|origin| origin_of(origin).ok_or(Error::new(Kind::BadOrigin)))
            .collect::<Result<Vec<String>, Error>>()?;
        Ok(Self {
            origins: origins.into(),
        })
    }

    /// The origins it takes as the application's own, each as an `Origin`
    /// names one.
    #[must_use]
    pub fn origins(&self) -> &[String] {
        &self.origins
    }

    /// Where a request of `method` that carries `site` of `Sec-Fetch-Site`
    /// and `origin` of `Origin` was sent from, as the browser says:
    ///
    /// 1. a safe method, `GET`, `HEAD`, `OPTIONS` or `TRACE`, changes
    ///    nothing, and is [`Sent::Own`];
    /// 2. a `Sec-Fetch-Site` of `same-origin`, or of `none`, a request the
    ///    person made by typing or by a bookmark, is [`Sent::Own`];
    /// 3. an `Origin`, where `Sec-Fetch-Site` says anything else, is
    ///    [`Sent::Own`] where it is one of the application's, and
    ///    [`Sent::Elsewhere`] where it is not, `null` among them, or where
    ///    it is sent twice or is not text;
    /// 4. a `Sec-Fetch-Site` with no `Origin` is [`Sent::Elsewhere`];
    /// 5. and a request that says neither is [`Sent::Unsaid`].
    ///
    /// The method is compared as written, so `get` is no safe method: HTTP
    /// methods are named in capitals.
    #[must_use]
    pub fn sent(&self, method: &str, site: Carried<'_>, origin: Carried<'_>) -> Sent {
        if SAFE_METHODS.contains(&method) {
            return Sent::Own;
        }
        if matches!(site.text(), Some("same-origin" | "none")) {
            return Sent::Own;
        }
        match (origin, origin.text()) {
            (_, Some(origin)) if self.trusts(origin) => Sent::Own,
            (Carried::One(_) | Carried::Unread | Carried::Many, _) => Sent::Elsewhere,
            (Carried::Absent, _) if site != Carried::Absent => Sent::Elsewhere,
            (Carried::Absent, _) => Sent::Unsaid,
        }
    }

    /// Whether a request of `method` that carries `site` and `origin`, as
    /// [`sent`](CrossSite::sent) reads them, may change something: where it
    /// is the application's own, and where it says neither, where it
    /// carries no session, so `form` is none, or carries back its session's
    /// token.
    ///
    /// # Errors
    ///
    /// [`Kind::CrossOrigin`] where the browser says another site sent the
    /// request, and [`Kind::FormToken`] where a request that says nothing
    /// of where it was sent from carries a session and not its token.
    pub fn check(
        &self,
        method: &str,
        site: Carried<'_>,
        origin: Carried<'_>,
        form: Option<Form<'_>>,
    ) -> Result<Sent, Error> {
        match self.sent(method, site, origin) {
            Sent::Own => Ok(Sent::Own),
            Sent::Elsewhere => Err(Error::new(Kind::CrossOrigin)),
            Sent::Unsaid if form.is_none_or(|form| form.holds()) => Ok(Sent::Unsaid),
            Sent::Unsaid => Err(Error::new(Kind::FormToken)),
        }
    }

    /// Whether `origin`, as a browser's `Origin` writes it, is one of the
    /// application's.
    fn trusts(&self, origin: &str) -> bool {
        origin_of(origin).is_some_and(|origin| self.origins.contains(&origin))
    }
}

#[cfg(test)]
mod tests;
