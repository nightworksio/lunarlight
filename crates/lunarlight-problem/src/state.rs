//! Where a problem stands.

use std::fmt;

/// Where a problem stands with respect to being put right.
///
/// It is of the one problem and not of its code: the same failure is the
/// reader's to mend today, and one they said they know of tomorrow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum State {
    /// The reader can put it right, where they read of it. What a problem is
    /// unless it says otherwise, and a document that has no `state` says it.
    #[default]
    Actionable,
    /// The reader has to act, somewhere else.
    Guided,
    /// Whatever raised it can put it right itself, once it is told to.
    Remediable,
    /// Nobody knows what puts it right, and what to do says whom to ask. To
    /// admit it costs the reader a question; to guess costs them an
    /// afternoon.
    Unknown,
    /// The reader said that they know, and it is not shown again until it
    /// comes back.
    Suppressed,
}

impl State {
    /// The state as every language spells it, and as a problem's document
    /// holds it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Actionable => "actionable",
            Self::Guided => "guided",
            Self::Remediable => "remediable",
            Self::Unknown => "unknown",
            Self::Suppressed => "suppressed",
        }
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
