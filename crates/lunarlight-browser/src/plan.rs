//! What a run is to shoot, and the bounds it holds itself and a page to.

use std::fmt;
use std::time::Duration;

use lunarlight_url::Url;

use crate::error::{Error, Reason};
use crate::frame::Limits;

/// The most pages a plan names.
pub const MOST_PAGES: usize = 256;

/// The most bytes of a page's address.
pub const MOST_URL: usize = 2048;

/// The most bytes of a marker.
pub const MOST_MARKER: usize = 64;

/// The most bytes of a marked element's name.
pub const MOST_NAME: usize = 64;

/// The most marked elements of a page a run shoots, unless it is told
/// otherwise: each is a capture of its own, and a page that marks more
/// than a few dozen marks them by mistake.
pub const MOST_ELEMENTS: usize = 64;

/// The longest side, in CSS pixels, of a viewport and of what one capture
/// holds. A browser draws a capture into one surface, and 16,384 is the
/// longest side the surfaces of most graphics hardware have.
pub const MOST_SIDE: u32 = 16_384;

/// How far from the document's corner, in CSS pixels, a page may say
/// anything is or reaches. No layout is this large, so a number past it
/// is a page's mistake or its mischief, and not a place to capture.
pub const MOST_COORDINATE: u64 = 1 << 24;

/// The attribute that marks an element, unless a plan names another: its
/// value is the element's name.
pub const MARKER: &str = "data-shot";

/// The viewport of a page, in CSS pixels, unless a plan names another.
pub const VIEWPORT: (u32, u32) = (1280, 800);

/// The device scale unless a plan names another, in hundredths: one device
/// pixel to a CSS pixel.
pub const SCALE: u32 = 100;

/// The least device scale a plan names, in hundredths.
pub const LEAST_SCALE: u32 = 25;

/// The most device scale a plan names, in hundredths.
pub const MOST_SCALE: u32 = 800;

/// How long a page has to be opened, loaded, measured and shot, unless a
/// plan says otherwise.
pub const WITHIN: Duration = Duration::from_secs(30);

/// How far a page is loaded before it is measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Wait {
    /// Until its `load` event: its images and style sheets are in.
    #[default]
    Loaded,
    /// Until its document is parsed, its `DOMContentLoaded`: sooner, and
    /// before its images are in.
    Parsed,
}

impl Wait {
    /// Both, in the order of the variants.
    pub const ALL: [Self; 2] = [Self::Loaded, Self::Parsed];

    /// Its name, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Loaded => "loaded",
            Self::Parsed => "parsed",
        }
    }
}

/// A rectangle of a document, in whole CSS pixels from the document's top
/// left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    /// How far right its left edge is. Below nothing only for an element
    /// that was not shot.
    pub x: i64,
    /// How far down its top edge is. Below nothing only for an element
    /// that was not shot.
    pub y: i64,
    /// How wide it is.
    pub width: u64,
    /// How high it is.
    pub height: u64,
}

/// A page's address: an `http` or `https` URL with no login, as a browser
/// reads it.
///
/// Its query may hold a token, so `Debug` and `Display` show it without
/// its query and its fragment; [`as_str`](Self::as_str) is all of it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Address(String);

impl Address {
    /// `text` read as a browser reads a URL, where it is one a run takes.
    pub(crate) fn read(text: &str) -> Option<Self> {
        if text.len() > MOST_URL {
            return None;
        }
        let url = Url::parse(text).ok()?;
        // An `http` or `https` URL that is read has a host: one without is
        // no URL.
        let web = matches!(url.scheme(), "http" | "https");
        (web && url.userinfo().is_none()).then(|| Self(url.expose_href().to_owned()))
    }

    /// The whole address, its query included.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The address without its query and its fragment.
    #[must_use]
    pub fn shown(&self) -> &str {
        self.0.split(['?', '#']).next().unwrap_or_default()
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.shown())
    }
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Address({})", self.shown())
    }
}

/// Whether `name` is an attribute name a run marks elements by: a
/// lower-case ASCII letter, then lower-case ASCII letters, digits and
/// hyphens, [`MOST_MARKER`] bytes at most.
///
/// An attribute's name in HTML is matched in lower case, and these are the
/// characters of every `data-` attribute a page is written with. None of
/// them means anything to a selector, so the measuring function finds the
/// elements by the name as it is.
#[must_use]
pub fn is_marker(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= MOST_MARKER
        && bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Whether `name` is a marked element's name a run takes: ASCII letters,
/// digits, `.`, `_` and `-`, no `.` first, [`MOST_NAME`] bytes at most and
/// one at least.
///
/// A name is what a caller keeps a shot by, most often a file's name. One
/// made of these alone holds no path separator, is not `.` or `..`, hides
/// no file, and reads the same on every file system.
#[must_use]
pub fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MOST_NAME
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// What a run shoots: the pages, the attribute that marks their elements,
/// the viewport and the device scale they are laid out at, how far each is
/// loaded and how long it then settles, how long each may take, and the
/// bounds each is held to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub(crate) urls: Vec<Address>,
    pub(crate) marker: String,
    pub(crate) viewport: (u32, u32),
    pub(crate) scale: u32,
    pub(crate) wait: Wait,
    pub(crate) settle: Duration,
    pub(crate) within: Duration,
    pub(crate) most_elements: usize,
    pub(crate) limits: Limits,
}

impl Plan {
    /// A plan of the pages at `urls`, in their order: marked by
    /// [`MARKER`], laid out at [`VIEWPORT`] and [`SCALE`], each loaded
    /// until its `load` event and measured at once, within [`WITHIN`],
    /// [`MOST_ELEMENTS`] elements of each at most, and every frame read
    /// within the default [`Limits`].
    ///
    /// # Errors
    ///
    /// [`Reason::NoPages`] for no page, [`Reason::TooManyPages`] for more
    /// than [`MOST_PAGES`], and [`Reason::BadUrl`], with the number of the
    /// page from 0, for an address that is no `http` or `https` URL with a
    /// host, holds a login, or is longer than [`MOST_URL`].
    pub fn new<U: AsRef<str>>(urls: impl IntoIterator<Item = U>) -> Result<Self, Error> {
        let mut pages = Vec::new();
        for (index, url) in urls.into_iter().enumerate() {
            if index >= MOST_PAGES {
                return Err(Error::new(Reason::TooManyPages));
            }
            let address = Address::read(url.as_ref());
            pages.push(address.ok_or_else(|| Error::new(Reason::BadUrl).at(index))?);
        }
        if pages.is_empty() {
            return Err(Error::new(Reason::NoPages));
        }
        Ok(Self {
            urls: pages,
            marker: MARKER.to_owned(),
            viewport: VIEWPORT,
            scale: SCALE,
            wait: Wait::Loaded,
            settle: Duration::ZERO,
            within: WITHIN,
            most_elements: MOST_ELEMENTS,
            limits: Limits::default(),
        })
    }

    /// The same, its elements marked by the attribute `marker`.
    ///
    /// # Errors
    ///
    /// [`Reason::BadMarker`] where [`is_marker`] says it is none.
    pub fn marker(self, marker: &str) -> Result<Self, Error> {
        if !is_marker(marker) {
            return Err(Error::new(Reason::BadMarker));
        }
        Ok(Self {
            marker: marker.to_owned(),
            ..self
        })
    }

    /// The same, each page laid out in a viewport `width` by `height` CSS
    /// pixels.
    ///
    /// # Errors
    ///
    /// [`Reason::BadViewport`] for a side of nothing or one longer than
    /// [`MOST_SIDE`].
    pub fn viewport(self, width: u32, height: u32) -> Result<Self, Error> {
        let fits = |side: u32| (1..=MOST_SIDE).contains(&side);
        if !fits(width) || !fits(height) {
            return Err(Error::new(Reason::BadViewport));
        }
        Ok(Self {
            viewport: (width, height),
            ..self
        })
    }

    /// The same, each page drawn with `hundredths` of a device pixel to a
    /// CSS pixel: 200 for a screen of double density.
    ///
    /// # Errors
    ///
    /// [`Reason::BadScale`] outside [`LEAST_SCALE`] to [`MOST_SCALE`].
    pub fn scale(self, hundredths: u32) -> Result<Self, Error> {
        if !(LEAST_SCALE..=MOST_SCALE).contains(&hundredths) {
            return Err(Error::new(Reason::BadScale));
        }
        Ok(Self {
            scale: hundredths,
            ..self
        })
    }

    /// The same, each page loaded as far as `wait` says.
    #[must_use]
    pub fn wait(self, wait: Wait) -> Self {
        Self { wait, ..self }
    }

    /// The same, each page left for `settle` once it is loaded, before it
    /// is measured: for a page that lays itself out again after its load,
    /// as one that draws with a script does. The time counts toward the
    /// page's bound.
    #[must_use]
    pub fn settle(self, settle: Duration) -> Self {
        Self { settle, ..self }
    }

    /// The same, each page given `within` from its tab being asked for to
    /// its last capture, after which it fails as
    /// [`Reason::TimedOut`] and the run goes on to the next.
    #[must_use]
    pub fn within(self, within: Duration) -> Self {
        Self { within, ..self }
    }

    /// The same, shooting `most` marked elements of a page at most; a page
    /// that marks more fails as [`Reason::TooMany`].
    #[must_use]
    pub fn most_elements(self, most: usize) -> Self {
        Self {
            most_elements: most,
            ..self
        }
    }

    /// The same, reading each frame within `limits`.
    #[must_use]
    pub fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// The pages, in their order.
    #[must_use]
    pub fn urls(&self) -> &[Address] {
        &self.urls
    }
}

#[cfg(test)]
mod tests;
