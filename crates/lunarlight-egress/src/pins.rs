//! A list of pins, one on each line, as a configuration writes it.
//!
//! A certificate is rotated by pinning the new one beside the old, so that
//! both pass while a service changes over, and the old one taken out once
//! it has. The pins are kept in a file or a setting of their own, one on
//! each line, and read here into a [`Policy`](crate::Policy)'s
//! [`pins`](crate::Policy::pins).
//!
//! A list is held to a bound in bytes and in pins, and a line that is no
//! pin, a pin listed twice and a list with no pin are refused, each by its
//! line. A list that came out empty or misspelt is a mistake found where
//! it is configured: read as no pins, it would trust every authority there
//! is, and a pin read wrong is a service that cannot be reached.

use std::collections::BTreeSet;

use lunarlight_lines::{Ends, Reason, Refusal, split};
use lunarlight_said::{Message, Sentence};

use crate::messages;
use crate::pin::Pin;

/// What is wrong with a list of pins. None of them holds a part of it, as
/// no [`Reason`] does: a line that is no pin may be anything its author
/// pasted, a key among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PinListFault {
    /// The list is longer than [`Pin::MOST_LIST_BYTES`], and none of it was
    /// read.
    TooLarge {
        /// The most bytes of a list that are read.
        most: usize,
    },
    /// A line is not a pin, a comment or blank: a pin is 64 lower-case
    /// hexadecimal digits, as [`Pin::parse`] reads one.
    NotAPin,
    /// A line lists a pin an earlier line lists already, which is a list
    /// copied over itself or a pin meant to be replaced.
    Duplicate,
    /// The list holds more pins than [`Pin::MOST_LISTED`].
    TooMany {
        /// The most pins of a list.
        most: usize,
    },
    /// The list holds no pin, which would accept no certificate at all.
    Empty,
}

impl PinListFault {
    /// The fault's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::NotAPin => "not_a_pin",
            Self::Duplicate => "duplicate",
            Self::TooMany { .. } => "too_many",
            Self::Empty => "empty",
        }
    }
}

impl PinListFault {
    /// What is wrong, without the line it is on, which the refusal adds.
    pub(crate) fn sentence(self) -> Sentence<'static> {
        match self {
            Self::TooLarge { most } => messages::pins_too_large(most),
            Self::NotAPin => messages::pins_not_a_pin(),
            Self::Duplicate => messages::pins_duplicate(),
            Self::TooMany { most } => messages::pins_too_many(most),
            Self::Empty => messages::pins_empty(),
        }
    }
}

impl PinListFault {
    fn message(self) -> Message<'static> {
        self.sentence().into()
    }
}

lunarlight_said::says!(PinListFault);

/// A line ends at `\n` or `\r\n`, as a configuration file's does.
impl Reason for PinListFault {
    const ENDS: Ends = Ends::Newline;

    fn name(self) -> &'static str {
        Self::name(self)
    }
}

/// Why a list of pins was refused, and where: `line 3: the pin is listed on
/// an earlier line already`.
///
/// [`at`](Refusal::at) is the first byte of the line at fault, past the
/// spaces it starts with, the end of the list where it holds no pin, or
/// the first byte past [`Pin::MOST_LIST_BYTES`].
pub type NotAPinList = Refusal<PinListFault>;

impl Pin {
    /// The most pins a list holds: a certificate in use, the next and the
    /// one before, for each of a few services, with room to spare. A list
    /// longer than this is no rotation.
    pub const MOST_LISTED: usize = 16;

    /// The most bytes of a list of pins that are read: the most pins, each
    /// on a line, with room for a comment beside each.
    pub const MOST_LIST_BYTES: usize = 8 << 10;

    /// The pins `text` lists, one on each line, in the order it lists them.
    ///
    /// Spaces and tabs around a pin are passed over, as is a blank line and
    /// a line whose first character past them is `#`, a comment that says
    /// which certificate a pin is. Every other line is a pin.
    ///
    /// ```
    /// use lunarlight_egress::{Pin, Policy};
    ///
    /// let listed = concat!(
    ///     "# the certificate in use\n",
    ///     "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n",
    ///     "# the next one\n",
    ///     "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\n",
    /// );
    /// let policy = Policy { pins: Some(Pin::list(listed)?), ..Policy::STANDARD };
    /// assert_eq!(policy.pins.map(|pins| pins.len()), Some(2));
    /// # Ok::<(), lunarlight_egress::NotAPinList>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A [`NotAPinList`] where the list is longer than [`Self::MOST_LIST_BYTES`],
    /// a line is not a pin, a pin is listed twice, there are more than
    /// [`Self::MOST_LISTED`] pins, or there is none.
    pub fn list(text: &str) -> Result<Vec<Self>, NotAPinList> {
        if text.len() > Self::MOST_LIST_BYTES {
            let limit = Self::MOST_LIST_BYTES;
            return Err(NotAPinList::new(
                PinListFault::TooLarge { most: limit },
                text,
                limit,
            ));
        }
        let mut pins = Vec::new();
        let mut seen = BTreeSet::new();
        for line in split(text, Ends::Newline) {
            let content = text.get(line.content.clone()).unwrap_or_default();
            let written = content.trim_matches([' ', '\t']);
            if written.is_empty() || written.starts_with('#') {
                continue;
            }
            // What is passed over is spaces and tabs, a byte each, so the
            // pin starts that many bytes into its line.
            let skipped = content
                .len()
                .saturating_sub(content.trim_start_matches([' ', '\t']).len());
            let at = line.content.start.saturating_add(skipped);
            let refused = |fault| Err(NotAPinList::new(fault, text, at));
            let Some(pin) = Self::parse(written) else {
                return refused(PinListFault::NotAPin);
            };
            if !seen.insert(pin.digest()) {
                return refused(PinListFault::Duplicate);
            }
            if pins.len() == Self::MOST_LISTED {
                let limit = Self::MOST_LISTED;
                return refused(PinListFault::TooMany { most: limit });
            }
            pins.push(pin);
        }
        if pins.is_empty() {
            return Err(NotAPinList::new(PinListFault::Empty, text, text.len()));
        }
        Ok(pins)
    }
}

#[cfg(test)]
mod tests;
