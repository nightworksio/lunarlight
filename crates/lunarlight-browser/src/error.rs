//! Why a frame was not read, a plan not made, or a page not shot.

use std::fmt;

use lunarlight_json::{Refusal, Refused};

/// Why a frame was not read, a plan not made, or a page not shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// A frame is not JSON.
    Unreadable,
    /// A frame is longer than the run reads.
    TooLarge,
    /// A frame nests deeper than the run reads.
    TooDeep,
    /// A frame names a member twice, which one reader takes as the first and
    /// another as the last, so it means two things.
    Repeated,
    /// A frame is JSON, and not written as the protocol writes one.
    Malformed,
    /// A plan names no page.
    NoPages,
    /// A plan names more pages than a run takes.
    TooManyPages,
    /// A page's address is no `http` or `https` URL with a host, holds a
    /// login, or is longer than a run takes.
    BadUrl,
    /// The marker is no attribute name a run takes: lower-case ASCII
    /// letters, digits and hyphens, a letter first.
    BadMarker,
    /// The viewport has a side of nothing, or one longer than a run takes.
    BadViewport,
    /// The device scale is outside what a run takes.
    BadScale,
    /// A page was not shot within its time.
    TimedOut,
    /// The browser could not go to the page.
    Navigation,
    /// The page's tab crashed or was closed under the run.
    Crashed,
    /// The browser answered a command with an error.
    Refused,
    /// What the page answered the measuring script with is not what the
    /// script writes.
    BadMeasure,
    /// A marked element's name is empty, too long, starts with a dot, or
    /// holds a character other than an ASCII letter, a digit, `.`, `_` and
    /// `-`.
    BadName,
    /// Two marked elements of a page have the same name.
    DuplicateName,
    /// A page marks more elements than a run shoots.
    TooMany,
    /// A rectangle the page answered with is further out than any page
    /// reaches.
    BadRect,
    /// What the browser answered a capture with is not a PNG in base64.
    BadImage,
    /// The connection to the browser ended.
    Closed,
}

impl Reason {
    /// Every reason, in the order of the variants.
    pub const ALL: [Self; 22] = [
        Self::Unreadable,
        Self::TooLarge,
        Self::TooDeep,
        Self::Repeated,
        Self::Malformed,
        Self::NoPages,
        Self::TooManyPages,
        Self::BadUrl,
        Self::BadMarker,
        Self::BadViewport,
        Self::BadScale,
        Self::TimedOut,
        Self::Navigation,
        Self::Crashed,
        Self::Refused,
        Self::BadMeasure,
        Self::BadName,
        Self::DuplicateName,
        Self::TooMany,
        Self::BadRect,
        Self::BadImage,
        Self::Closed,
    ];

    /// The reason's name, in `snake_case`: the word a vector expects, the
    /// same in every language whatever the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::TooLarge => "too_large",
            Self::TooDeep => "too_deep",
            Self::Repeated => "repeated",
            Self::Malformed => "malformed",
            Self::NoPages => "no_pages",
            Self::TooManyPages => "too_many_pages",
            Self::BadUrl => "bad_url",
            Self::BadMarker => "bad_marker",
            Self::BadViewport => "bad_viewport",
            Self::BadScale => "bad_scale",
            Self::TimedOut => "timed_out",
            Self::Navigation => "navigation",
            Self::Crashed => "crashed",
            Self::Refused => "refused",
            Self::BadMeasure => "bad_measure",
            Self::BadName => "bad_name",
            Self::DuplicateName => "duplicate_name",
            Self::TooMany => "too_many",
            Self::BadRect => "bad_rect",
            Self::BadImage => "bad_image",
            Self::Closed => "closed",
        }
    }

    /// What the reason means, as a sentence without its full stop.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::Unreadable => "the frame is not JSON",
            Self::TooLarge => "the frame is longer than the run reads",
            Self::TooDeep => "the frame nests deeper than the run reads",
            Self::Repeated => "the frame names a member twice",
            Self::Malformed => "the frame is not written as the protocol writes one",
            Self::NoPages => "the plan names no page",
            Self::TooManyPages => "the plan names more pages than a run takes",
            Self::BadUrl => "the page's address is no http or https URL a run takes",
            Self::BadMarker => "the marker is no attribute name a run takes",
            Self::BadViewport => "the viewport has a side a run does not take",
            Self::BadScale => "the device scale is outside what a run takes",
            Self::TimedOut => "the page was not shot within its time",
            Self::Navigation => "the browser could not go to the page",
            Self::Crashed => "the page's tab crashed or was closed",
            Self::Refused => "the browser answered a command with an error",
            Self::BadMeasure => "the page did not answer the measuring script as it writes",
            Self::BadName => "a marked element's name is not one a run takes",
            Self::DuplicateName => "two marked elements have the same name",
            Self::TooMany => "the page marks more elements than a run shoots",
            Self::BadRect => "a rectangle is further out than any page reaches",
            Self::BadImage => "the browser's capture is not a PNG in base64",
            Self::Closed => "the connection to the browser ended",
        }
    }
}

/// Why a frame was not read or a plan not made.
///
/// It holds a reason and a number, and never a frame or an address, so any
/// of it may be printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Error {
    reason: Reason,
    at: Option<usize>,
}

impl Error {
    /// An error for `reason` and nothing more.
    pub(crate) const fn new(reason: Reason) -> Self {
        Self { reason, at: None }
    }

    /// The error, at byte `at` of the frame, or at the page numbered `at`
    /// of a plan, from 0.
    pub(crate) const fn at(self, at: usize) -> Self {
        Self {
            at: Some(at),
            ..self
        }
    }

    /// Why it failed.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// Its reason's name, in `snake_case`, as [`Reason::name`] says it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// The byte of the frame where it is wrong, where a frame was read; or
    /// the number of the page whose address was refused, from 0, for
    /// [`Reason::BadUrl`].
    #[must_use]
    pub const fn offset(&self) -> Option<usize> {
        self.at
    }
}

/// What a text that is no frame is refused as: JSON that is no object is
/// malformed, as a frame that is not written as its protocol writes one.
impl Refusal for Reason {
    const TOO_LARGE: Self = Self::TooLarge;
    const TOO_DEEP: Self = Self::TooDeep;
    const REPEATED: Self = Self::Repeated;
    const UNREADABLE: Self = Self::Unreadable;
    const NOT_AN_OBJECT: Self = Self::Malformed;
}

/// A text that is no frame, at the byte it is wrong at.
impl From<Refused<Reason>> for Error {
    fn from(refused: Refused<Reason>) -> Self {
        Self::new(refused.reason).at(refused.at)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.reason.says())?;
        match (self.reason, self.at) {
            (Reason::BadUrl, Some(at)) => write!(f, ", at page {at}"),
            (_, Some(at)) => write!(f, ", at byte {at}"),
            (_, None) => Ok(()),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn each_reason_has_its_own_name_and_sentence() {
        let names: BTreeSet<&str> = Reason::ALL.iter().map(|reason| reason.name()).collect();
        assert_eq!(names.len(), Reason::ALL.len());
        let sayings: BTreeSet<&str> = Reason::ALL.iter().map(|reason| reason.says()).collect();
        assert_eq!(sayings.len(), Reason::ALL.len());
        for reason in Reason::ALL {
            let error = Error::new(reason);
            assert_eq!(error.reason(), reason);
            assert_eq!(error.kind(), reason.name());
            assert_eq!(error.to_string(), reason.says());
            assert_eq!(error.offset(), None);
            assert_ne!(reason.name(), "");
            assert_ne!(reason.says(), "");
        }
    }

    #[test]
    fn an_error_says_where_and_nothing_of_the_frame() {
        let unreadable = Error::new(Reason::Unreadable).at(7);
        assert_eq!(unreadable.offset(), Some(7));
        assert_eq!(unreadable.to_string(), "the frame is not JSON, at byte 7");
        let address = Error::new(Reason::BadUrl).at(2);
        assert_eq!(
            address.to_string(),
            "the page's address is no http or https URL a run takes, at page 2"
        );
        let boxed: Box<dyn std::error::Error> = Box::new(unreadable);
        assert!(boxed.source().is_none());
    }
}
