//! A notice that is read aloud where the focus is not.

use crate::Attribute;
use crate::attribute::has;

/// How soon a notice is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Urgency {
    /// Once what is being read is done: `status`.
    Polite,
    /// At once, over what is being read: `alert`. For what a person has to
    /// know before they go on, since it takes the word from them.
    Assertive,
}

impl Urgency {
    /// Both.
    pub const ALL: [Self; 2] = [Self::Polite, Self::Assertive];

    /// The urgency's name, the value of `aria-live`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Polite => "polite",
            Self::Assertive => "assertive",
        }
    }

    /// The attributes of the element notices of this urgency are written in.
    /// It is in the page, and empty, from the start: a screen reader reads
    /// what changes in one it knows, and not one that comes with its text.
    #[must_use]
    pub fn region(self) -> Vec<Attribute> {
        let role = match self {
            Self::Polite => "status",
            Self::Assertive => "alert",
        };
        vec![
            has("role", role),
            has("aria-live", self.name()),
            has("aria-atomic", "true"),
        ]
    }
}

lunarlight_named::named!(Urgency);

/// What tells a notice from the same one before it: a space that is not
/// seen or said, but is a change.
pub(crate) const AGAIN: char = '\u{a0}';

/// The notices of one region, and the last that was written there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notices {
    written: String,
}

impl Notices {
    /// A region in which nothing was written.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            written: String::new(),
        }
    }

    /// The text to write in the region for `text` to be read. The same
    /// notice twice is written another way the second time, or nothing would
    /// change and nothing be read: two rows saved are two notices.
    pub fn say(&mut self, text: &str) -> &str {
        let again = self.written == text;
        text.clone_into(&mut self.written);
        if again {
            self.written.push(AGAIN);
        }
        &self.written
    }
}
