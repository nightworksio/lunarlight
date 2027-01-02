//! Where reading a page stopped short of its end, and why.

use lunarlight_lines::{Ends, Reason, Refusal};
use lunarlight_said::Message;

use crate::messages;

/// Why a page was read no further. None of them holds a part of the page,
/// as no [`Reason`] does: a page may hold anything its writer put there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StopKind {
    /// The page is larger than the limits read, and none of it was read.
    TooLarge {
        /// The most bytes the limits read.
        most: usize,
    },
    /// Its elements nest deeper than the limits read.
    TooDeep {
        /// The deepest the limits read.
        most: usize,
    },
    /// The page ends inside a tag, as a page cut off on its way often
    /// does. A browser drops such a tag with every byte after its `<`.
    Syntax,
}

impl StopKind {
    /// Every kind, each with a limit of 0, in the order they are declared.
    pub const ALL: [Self; 3] = [
        Self::TooLarge { most: 0 },
        Self::TooDeep { most: 0 },
        Self::Syntax,
    ];

    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::TooDeep { .. } => "too_deep",
            Self::Syntax => "syntax",
        }
    }

    /// The limit the page passed, for a kind that is one: in bytes, or in
    /// elements within one another.
    #[must_use]
    pub const fn most(self) -> Option<usize> {
        match self {
            Self::TooLarge { most: limit } | Self::TooDeep { most: limit } => Some(limit),
            Self::Syntax => None,
        }
    }
}

impl StopKind {
    /// What the kind says, the same in every language.
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLarge { most } => messages::stop_too_large(most),
            Self::TooDeep { most } => messages::stop_too_deep(most),
            Self::Syntax => messages::stop_syntax(),
        }
    }
}

lunarlight_said::says!(StopKind);

/// A line ends at `\n`, as the HTML reader counts lines.
impl Reason for StopKind {
    const ENDS: Ends = Ends::Newline;

    fn name(self) -> &'static str {
        Self::name(self)
    }
}

/// Where reading a page stopped, and why: `line 3: the page ends inside a
/// tag`.
///
/// [`at`](Refusal::at) is the byte of the page where the tag that stopped
/// it starts, the one too deep or the one the page ends inside, or, for a
/// page too large, the first byte past the limit.
pub type Stop = Refusal<StopKind>;

/// The HTML reader's `error`, of `html`, as where the page stopped. The
/// reader is given no bound of text, so an element too deep and a tag the
/// page ends inside are all that stop it.
pub(crate) fn from_html(error: lunarlight_xml::Error, html: &str) -> Stop {
    let kind = match error.reason() {
        lunarlight_xml::Kind::TooDeep { most: limit } => StopKind::TooDeep { most: limit },
        _ => StopKind::Syntax,
    };
    Stop::new(kind, html, error.at())
}

#[cfg(test)]
mod tests;
