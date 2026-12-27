//! Why a reader refused a text, and where: the one shape of every reader's
//! error.

use std::fmt;

use lunarlight_said::{Message, Said, Says};

use crate::messages;
use crate::place::Place;
use crate::split::{Ends, line_in};

/// The kinds of fault a reader refuses a text for: an enum of the reader's
/// own, named `Kind`, which a [`Refusal`] holds.
///
/// None of them holds a part of the text. A text may hold anything its
/// author wrote, a credential included, and an error is the thing most
/// often printed. A kind holds numbers at most, such as the limit a text
/// passed, and [`Refusal::at`] says where to look instead.
pub trait Reason: Copy + fmt::Debug + fmt::Display {
    /// The line ends of the reader's format, which the line of a refusal
    /// is counted by.
    const ENDS: Ends;

    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects. It is
    /// the same in every language.
    fn name(self) -> &'static str;
}

/// Why a reader refused a text, and where: its [`Reason`] and the
/// [`Place`] of the fault.
///
/// Every reader that refuses a text at a byte of it answers the same
/// questions the same way, so each names this its `Error`, `pub type Error
/// = lunarlight_lines::Refusal<Kind>;`, and says there what
/// [`at`](Self::at) points to for its kinds. It holds the kind and two
/// numbers, so it may be printed anywhere: it is written `line 3: ` and the
/// kind's sentence.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Refusal<K> {
    kind: K,
    place: Place,
}

impl<K: Reason> Refusal<K> {
    /// The refusal for `kind` at byte `at` of `text`, on the line the
    /// reader's line ends put it on. An offset past the end is kept as it
    /// is, on the last line, as a [`Place`] keeps it.
    #[must_use]
    pub fn new(kind: K, text: &str, at: usize) -> Self {
        Self {
            kind,
            place: Place::new(text, K::ENDS, at),
        }
    }

    /// The refusal for `kind` at byte `at` of `bytes`, which need not all
    /// be UTF-8: a reader that takes bytes refuses them before it has a
    /// text, for their size or their encoding. The line is counted in all
    /// the bytes before `at`, as [`new`](Self::new) counts it in a text: a
    /// line end is a byte of ASCII, which UTF-8 never puts inside a
    /// character, so a byte that is no text ends no line and hides none,
    /// and the line is the one an editor shows the byte on.
    #[must_use]
    pub fn in_bytes(kind: K, bytes: &[u8], at: usize) -> Self {
        Self {
            kind,
            place: Place::at(at, line_in(bytes, K::ENDS, at)),
        }
    }

    /// The refusal for `kind` at `place`, whose line whoever makes it has
    /// counted by the reader's line ends already: an editor that knows how
    /// many lines are before each part of a text counts none again.
    #[must_use]
    pub const fn on(kind: K, place: Place) -> Self {
        Self { kind, place }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> K {
        self.kind
    }

    /// What is wrong, in `snake_case`: the [`name`](Reason::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// Where it is, in bytes from the start of the text.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.place.offset()
    }

    /// The line [`at`](Self::at) is on, counted from one, by the line ends
    /// of the reader's format.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.place.line()
    }

    /// The byte and its line, as one [`Place`].
    #[must_use]
    pub const fn place(&self) -> Place {
        self.place
    }
}

/// `line 3: ` and the kind's sentence.
impl<K: Reason> fmt::Display for Refusal<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.place, self.kind)
    }
}

/// The line, a number, and the kind's message within the one that places it,
/// for a reader whose kinds are messages.
impl<K: Reason + Says> Says for Refusal<K> {
    fn said(&self) -> Said<'_> {
        on_line(self.line(), &self.kind).into()
    }
}

/// `fault` on the line `line`, counted from one: `line 3: ` and what it says,
/// each a part of one message, for an error that is no [`Refusal`] and names
/// a line as one does.
#[must_use]
pub fn on_line(line: usize, fault: &dyn Says) -> Message<'_> {
    messages::on_line(line, fault)
}

/// The kind, the byte and the line, each a field of its own, as a log
/// reads them, under the name each reader gives it: `Error`.
impl<K: Reason> fmt::Debug for Refusal<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind)
            .field("at", &self.place.offset())
            .field("line", &self.place.line())
            .finish()
    }
}

impl<K: Reason> std::error::Error for Refusal<K> {}

#[cfg(test)]
mod tests;
