//! Why a reader refused bytes that are no text, and where: the one shape of
//! every such reader's error.

use std::fmt;

use lunarlight_said::{Message, Said, Says};

/// The kinds of fault a reader of bytes refuses them for: an enum of the
/// reader's own, named `Kind`, which a [`ByteRefusal`] holds.
///
/// A reader of bytes that are no text, an archive or a packed stream, has
/// no line to place a fault on. It places one by a count of its own: the
/// byte it stood at, or the header it read. What the count counts is the
/// reader's to say, in [`placed`](Self::placed) and in the doc of its
/// `Error`.
///
/// None of the kinds holds a part of the bytes: they may hold anything,
/// and an error is the thing most often printed. A kind holds numbers at
/// most, such as the limit the bytes passed.
pub trait ByteReason: Copy + fmt::Debug + Says {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    fn name(self) -> &'static str;

    /// Whether the bytes passed one of the reader's limits, which a caller
    /// may raise, rather than being wrong.
    fn is_limit(self) -> bool;

    /// The kind's message `fault` at the count `at`, in the reader's own
    /// words: `byte 9: ` or `header 3: ` and what the kind says.
    fn placed(at: usize, fault: &Self) -> Message<'_>;
}

/// Why a reader refused bytes, and where: its [`ByteReason`] and the count
/// it stood at.
///
/// Every reader of bytes that are no text answers the same questions the
/// same way, so each names this its `Error`, `pub type Error =
/// lunarlight_lines::ByteRefusal<Kind>;`, and says there what
/// [`at`](Self::at) counts for its kinds. It holds the kind and a number,
/// so it may be printed anywhere.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ByteRefusal<K> {
    kind: K,
    at: usize,
}

impl<K: ByteReason> ByteRefusal<K> {
    /// The refusal for `kind` at the count `at`.
    #[must_use]
    pub const fn new(kind: K, at: usize) -> Self {
        Self { kind, at }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> K {
        self.kind
    }

    /// What is wrong, in `snake_case`: the [`name`](ByteReason::name) of
    /// the [`reason`](Self::reason).
    #[must_use]
    pub fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// Where it is, as the reader counts: a byte or a header, as its
    /// `Error` says.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// Whether the bytes passed a limit, as the
    /// [`reason`](Self::reason) says.
    #[must_use]
    pub fn is_limit(&self) -> bool {
        self.kind.is_limit()
    }
}

/// The count and the kind's sentence, in the reader's words.
impl<K: ByteReason> fmt::Display for ByteRefusal<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&K::placed(self.at, &self.kind), f)
    }
}

/// The count and the kind's message within the reader's message that
/// places it.
impl<K: ByteReason> Says for ByteRefusal<K> {
    fn said(&self) -> Said<'_> {
        K::placed(self.at, &self.kind).into()
    }
}

/// The kind and the count, each a field of its own, as a log reads them,
/// under the name each reader gives it: `Error`.
impl<K: ByteReason> fmt::Debug for ByteRefusal<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind)
            .field("at", &self.at)
            .finish()
    }
}

impl<K: ByteReason> std::error::Error for ByteRefusal<K> {}

#[cfg(test)]
mod tests;
