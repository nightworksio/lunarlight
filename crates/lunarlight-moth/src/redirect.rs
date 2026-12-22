//! A redirect: an answer that sends a browser on, to a place the
//! application chose.

use std::fmt;

use http::header::LOCATION;
use http::{HeaderValue, StatusCode};
use lunarlight_http::base::{has_login, origin_of};
use lunarlight_http::{Base, Plain};

use crate::answer::{Answer, Answered, empty};
use crate::feature::FeatureRefusal;
use crate::refusal::Refusal;

/// The origins an application sends a browser on to besides its own: its
/// sign-in service, say, or a payment page.
///
/// An application that redirects to whatever a request names, a `next`
/// in its query, sends its users wherever a link's writer likes, under its
/// own name. So a redirect away from the application names its place in
/// full, and the place is at an origin listed here, or it is not made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Destinations(Vec<String>);

impl Destinations {
    /// The list of `origins`, each an origin such as
    /// `https://id.example`: `http` or `https` and an authority with
    /// nothing after it but a `/`. Each is compared as a browser writes
    /// one, its scheme and host in lower case and its port only where it
    /// is not its scheme's own.
    ///
    /// # Errors
    ///
    /// [`RedirectError::Origin`] where one of `origins` is no origin
    /// alone.
    pub fn listed<'o>(origins: impl IntoIterator<Item = &'o str>) -> Result<Self, RedirectError> {
        origins
            .into_iter()
            .map(|origin| {
                Base::new(origin, Plain::Allowed)
                    .ok()
                    .filter(Base::is_origin)
                    .map(|base| base.origin())
                    .ok_or(RedirectError::Origin)
            })
            .collect::<Result<Vec<String>, RedirectError>>()
            .map(Self)
    }

    /// Whether `url` is at one of the origins: an `http` or `https` URL
    /// whose origin every reader of it finds, and finds listed.
    #[must_use]
    pub fn hold(&self, url: &str) -> bool {
        origin_of(url).is_some_and(|origin| self.0.contains(&origin))
    }
}

/// An answer that sends a browser on to another place: a `303` unless it
/// is named otherwise, with the place in its `Location`.
///
/// The place is a path of the application's own, through
/// [`Redirect::to`], or a URL at an origin the application listed, through
/// [`Redirect::away`]. Anything else is refused as the redirect is made,
/// and so is never sent: a redirect is not made of a text nobody checked.
///
/// A `303` has the browser fetch the place with a `GET`, which is what
/// follows a form that was posted. [`Redirect::found`] is the `302` older
/// clients know, and [`Redirect::temporary`] and [`Redirect::permanent`]
/// are the `307` and the `308`, which have the request sent again as it
/// was, with its method and its body.
///
/// ```
/// use lunarlight_moth::{Answer, Destinations, Redirect, RedirectError};
///
/// let saved = Redirect::to("/notes/7?saved=1")?;
/// assert_eq!((saved.status().as_u16(), saved.location()), (303, "/notes/7?saved=1"));
/// assert_eq!(Redirect::to("/new")?.permanent().status().as_u16(), 308);
///
/// // A path is on this origin, and what a browser would read as another is none.
/// assert_eq!(Redirect::to("//evil.example"), Err(RedirectError::Authority));
/// assert_eq!(Redirect::to("/\\evil.example"), Err(RedirectError::Character { at: 1 }));
/// assert_eq!(Redirect::to("https://evil.example/"), Err(RedirectError::Relative));
///
/// // A URL is at an origin the application listed.
/// let listed = Destinations::listed(["https://id.example"])?;
/// assert!(Redirect::away("https://id.example/sign-in", &listed).is_ok());
/// assert_eq!(
///     Redirect::away("https://evil.example/", &listed),
///     Err(RedirectError::Unlisted)
/// );
/// # Ok::<(), RedirectError>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Redirect {
    status: StatusCode,
    location: String,
}

impl Redirect {
    /// A redirect to `path`, a path of the application's own with the
    /// query and the fragment it has: it starts with one `/`.
    ///
    /// # Errors
    ///
    /// [`RedirectError::Character`] where `path` holds a `\`, which a
    /// browser reads as a `/`, a space, a control character, which a
    /// browser drops, or a character that is not ASCII, which a URL
    /// percent-encodes; [`RedirectError::Relative`] where it does not
    /// start with a `/`; and [`RedirectError::Authority`] where it starts
    /// with two, which a browser reads as a host.
    pub fn to(path: &str) -> Result<Self, RedirectError> {
        written(path)?;
        if !path.starts_with('/') {
            return Err(RedirectError::Relative);
        }
        if path.starts_with("//") {
            return Err(RedirectError::Authority);
        }
        Ok(Self::of(path))
    }

    /// A redirect to `url`, an `http` or `https` URL at one of the
    /// origins `listed`.
    ///
    /// # Errors
    ///
    /// [`RedirectError::Character`] as [`Redirect::to`] has it;
    /// [`RedirectError::Login`] where `url` carries a login, which a
    /// browser would send on; [`RedirectError::Url`] where it is no `http`
    /// or `https` URL whose origin every reader of it finds; and
    /// [`RedirectError::Unlisted`] where its origin is not one of
    /// `listed`.
    pub fn away(url: &str, listed: &Destinations) -> Result<Self, RedirectError> {
        written(url)?;
        if has_login(url) {
            return Err(RedirectError::Login);
        }
        if origin_of(url).is_none() {
            return Err(RedirectError::Url);
        }
        if !listed.hold(url) {
            return Err(RedirectError::Unlisted);
        }
        Ok(Self::of(url))
    }

    /// The `303` to `location`, which was checked.
    fn of(location: &str) -> Self {
        Self {
            status: StatusCode::SEE_OTHER,
            location: location.to_owned(),
        }
    }

    /// The same redirect as a `302`, which older clients know, and follow
    /// with a `GET` whatever the request's method was.
    #[must_use]
    pub fn found(mut self) -> Self {
        self.status = StatusCode::FOUND;
        self
    }

    /// The same redirect as a `307`: the request is sent again as it was,
    /// to the place, this once.
    #[must_use]
    pub fn temporary(mut self) -> Self {
        self.status = StatusCode::TEMPORARY_REDIRECT;
        self
    }

    /// The same redirect as a `308`: the request is sent again as it was,
    /// to the place, and so is each one after it.
    #[must_use]
    pub fn permanent(mut self) -> Self {
        self.status = StatusCode::PERMANENT_REDIRECT;
        self
    }

    /// The status it answers with.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.status
    }

    /// The place it sends a browser on to, as its `Location` writes it.
    #[must_use]
    pub fn location(&self) -> &str {
        &self.location
    }
}

/// Its status alone: the place may carry a token in its query.
impl fmt::Debug for Redirect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Redirect")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

impl Answer for Redirect {
    fn answer(self) -> Answered {
        let mut response = empty(self.status);
        // A place is printable ASCII, which a header's value holds as it is.
        if let Ok(location) = HeaderValue::from_str(&self.location) {
            response.headers_mut().insert(LOCATION, location);
        }
        response.answer()
    }
}

/// `location` where each byte of it is one a URL writes as it is, and
/// reads one way: printable ASCII with no space and no `\`.
fn written(location: &str) -> Result<(), RedirectError> {
    let strange = |byte: u8| !byte.is_ascii_graphic() || byte == b'\\';
    match location.bytes().position(strange) {
        Some(at) => Err(RedirectError::Character { at }),
        None => Ok(()),
    }
}

/// Why a redirect is not made, or a list of origins not kept: it holds
/// nothing of the place, which may carry a token.
///
/// A handler that redirects to a place its request named answers with it
/// as a [`Refusal::Feature`] of the kind `redirect`, a `400`, as the
/// request asked for a place the application does not send to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RedirectError {
    /// The place holds a `\`, a space, a control character or a character
    /// that is not ASCII.
    Character {
        /// The byte of the place the character is at, the first being 0.
        at: usize,
    },
    /// The path does not start with a `/`: it is relative, or a URL.
    Relative,
    /// The path starts with `//`, which a browser reads as a host.
    Authority,
    /// The URL carries a login.
    Login,
    /// The URL is no `http` or `https` URL whose origin every reader of
    /// it finds.
    Url,
    /// The URL's origin is not one the application listed.
    Unlisted,
    /// A listed origin is no origin alone.
    Origin,
}

impl RedirectError {
    /// Its kind, in `snake_case`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Character { .. } => "character",
            Self::Relative => "relative",
            Self::Authority => "authority",
            Self::Login => "login",
            Self::Url => "url",
            Self::Unlisted => "unlisted",
            Self::Origin => "origin",
        }
    }
}

impl fmt::Display for RedirectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Character { at } => write!(
                f,
                "a redirect's place holds a character a URL does not write as it is, at byte {at}"
            ),
            Self::Relative => f.write_str("a redirect's path does not start with a `/`"),
            Self::Authority => {
                f.write_str("a redirect's path starts with `//`, which is read as a host")
            }
            Self::Login => f.write_str("a redirect's URL carries a login"),
            Self::Url => f.write_str(
                "a redirect's URL is no http or https URL whose origin every reader finds",
            ),
            Self::Unlisted => {
                f.write_str("a redirect's URL is at an origin the application does not list")
            }
            Self::Origin => f.write_str("an origin listed for redirects is no origin alone"),
        }
    }
}

impl std::error::Error for RedirectError {}

impl From<RedirectError> for Refusal {
    fn from(refused: RedirectError) -> Self {
        FeatureRefusal::new(refused, "redirect", StatusCode::BAD_REQUEST)
            .because(Some(refused.kind()))
            .explained(
                "The place the request asks to be sent on to is not one the application sends to.",
                "The request was not acted on.",
                "Ask for a path of the application's own, or a URL at an origin it lists.",
            )
            .into()
    }
}

/// Answered as the refusal it is.
impl Answer for RedirectError {
    fn answer(self) -> Answered {
        Refusal::from(self).answer()
    }
}

#[cfg(test)]
mod tests;
