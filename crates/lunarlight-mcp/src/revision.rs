//! The revisions of the protocol a session speaks, and which of them a
//! client and this server settle on.

/// A revision of the protocol, named by the date it was published on.
///
/// They are ordered oldest first, so a rule that came with one revision is
/// asked as `revision >= Revision::June2025`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Revision {
    /// `2025-03-26`: the one revision that takes a batch of messages.
    March2025,
    /// `2025-06-18`: titles, structured tool output and links to resources,
    /// and no batches.
    June2025,
    /// `2025-11-25`: arguments off a tool's schema are the tool's own
    /// failure, and a stream is primed with an event to resume from.
    November2025,
}

impl Revision {
    /// Every revision spoken, oldest first.
    pub const ALL: [Self; 3] = [Self::March2025, Self::June2025, Self::November2025];

    /// The newest revision spoken, which a client that asks for one this
    /// server does not speak is answered with.
    pub const LATEST: Self = Self::November2025;

    /// The revision a request over HTTP is of where no header names one and
    /// nothing else tells, as the protocol says to assume.
    pub const ASSUMED: Self = Self::March2025;

    /// The revision as the protocol writes it: its date.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::March2025 => "2025-03-26",
            Self::June2025 => "2025-06-18",
            Self::November2025 => "2025-11-25",
        }
    }

    /// The revision a session is held in once a client asked for
    /// `requested`: the same where it is spoken, as the protocol asks, and
    /// otherwise the newest, which the client takes or disconnects over.
    #[must_use]
    pub fn negotiate(requested: &str) -> Self {
        Self::named(requested).unwrap_or(Self::LATEST)
    }

    /// Whether a message may be a batch, an array of messages, which
    /// `2025-03-26` alone takes.
    #[must_use]
    pub fn batches(self) -> bool {
        self == Self::March2025
    }
}

// `Revision::named`, the revision a name names where it is one of those
// spoken. A name is compared as it is written, so one with space around it
// or in another form is none.
lunarlight_named::named!(Revision);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_revision_is_named_by_its_date_and_read_back() {
        let names: Vec<&str> = Revision::ALL.into_iter().map(Revision::name).collect();
        assert_eq!(names, ["2025-03-26", "2025-06-18", "2025-11-25"]);
        for revision in Revision::ALL {
            assert_eq!(Revision::named(revision.name()), Some(revision));
        }
        assert_eq!(Revision::named("2024-11-05"), None);
        assert_eq!(Revision::named(" 2025-06-18"), None);
        assert_eq!(Revision::named(""), None);
    }

    #[test]
    fn a_spoken_revision_is_kept_and_any_other_answered_with_the_newest() {
        assert_eq!(Revision::negotiate("2025-03-26"), Revision::March2025);
        assert_eq!(Revision::negotiate("2025-06-18"), Revision::June2025);
        assert_eq!(Revision::negotiate("2025-11-25"), Revision::November2025);
        assert_eq!(Revision::negotiate("2024-11-05"), Revision::LATEST);
        assert_eq!(Revision::negotiate("2099-01-01"), Revision::LATEST);
        assert_eq!(Revision::LATEST, Revision::November2025);
        assert_eq!(Revision::ASSUMED, Revision::March2025);
    }

    #[test]
    fn the_revisions_are_ordered_and_only_the_oldest_takes_a_batch() {
        assert!(Revision::March2025 < Revision::June2025);
        assert!(Revision::June2025 < Revision::November2025);
        assert!(Revision::March2025.batches());
        assert!(!Revision::June2025.batches());
        assert!(!Revision::November2025.batches());
    }
}
