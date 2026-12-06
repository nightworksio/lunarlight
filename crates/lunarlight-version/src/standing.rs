//! How one version stands against another, and how large the step is.

use std::cmp::Ordering;

/// How one version stands against another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Standing {
    /// The first is earlier than the second.
    Earlier,
    /// The two are the same version, as their scheme orders them, however
    /// they are spelled: `1.0` and `1.0.0` in PEP 440, two `SemVer` versions
    /// that differ only in their build.
    Same,
    /// The first is later than the second.
    Later,
    /// The two cannot be ordered: they are of different schemes, or their
    /// scheme gives them no order.
    Untellable,
}

impl Standing {
    /// The standing's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Earlier => "earlier",
            Self::Same => "same",
            Self::Later => "later",
            Self::Untellable => "untellable",
        }
    }

    /// The same standing read from the other side.
    #[must_use]
    pub const fn reversed(self) -> Self {
        match self {
            Self::Earlier => Self::Later,
            Self::Later => Self::Earlier,
            other => other,
        }
    }

    /// The ordering it is, where it is one.
    #[must_use]
    pub const fn ordering(self) -> Option<Ordering> {
        match self {
            Self::Earlier => Some(Ordering::Less),
            Self::Same => Some(Ordering::Equal),
            Self::Later => Some(Ordering::Greater),
            Self::Untellable => None,
        }
    }
}

impl From<Ordering> for Standing {
    fn from(ordering: Ordering) -> Self {
        match ordering {
            Ordering::Less => Self::Earlier,
            Ordering::Equal => Self::Same,
            Ordering::Greater => Self::Later,
        }
    }
}

/// How large a step from one version to another is, named after the first
/// part of the version that moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// Nothing moved: the two are the same version.
    Same,
    /// Only what does not order versions moved: `SemVer`'s build metadata,
    /// PEP 440's local label, or an image tag's suffix.
    Build,
    /// Only a post-release moved: PEP 440's `.post1`, Composer's `-patch1`.
    Post,
    /// Only a pre-release moved: `-rc.1`, `a1`, `-beta2`, `-dev`, or
    /// whether there is one.
    PreRelease,
    /// The third number moved, or one after it, and none before.
    Patch,
    /// The second number moved, and the first did not.
    Minor,
    /// The first number moved.
    Major,
    /// PEP 440's epoch moved, which starts the numbering again.
    Epoch,
    /// The two cannot be compared, so the size of the step is unknown.
    Untellable,
}

impl Step {
    /// The step's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Same => "same",
            Self::Build => "build",
            Self::Post => "post",
            Self::PreRelease => "pre_release",
            Self::Patch => "patch",
            Self::Minor => "minor",
            Self::Major => "major",
            Self::Epoch => "epoch",
            Self::Untellable => "untellable",
        }
    }

    /// The step a number at `index` of a release names, counted from 0.
    pub(crate) const fn of_number(index: usize) -> Self {
        match index {
            0 => Self::Major,
            1 => Self::Minor,
            _ => Self::Patch,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_standing_is_named_reversed_and_an_ordering() {
        let all = [
            (
                Standing::Earlier,
                "earlier",
                Standing::Later,
                Some(Ordering::Less),
            ),
            (
                Standing::Same,
                "same",
                Standing::Same,
                Some(Ordering::Equal),
            ),
            (
                Standing::Later,
                "later",
                Standing::Earlier,
                Some(Ordering::Greater),
            ),
            (
                Standing::Untellable,
                "untellable",
                Standing::Untellable,
                None,
            ),
        ];
        for (standing, name, reversed, ordering) in all {
            assert_eq!(standing.name(), name);
            assert_eq!(standing.reversed(), reversed);
            assert_eq!(standing.ordering(), ordering);
            if let Some(ordering) = ordering {
                assert_eq!(Standing::from(ordering), standing);
            }
        }
    }

    #[test]
    fn a_step_is_named_and_a_number_names_its_step() {
        let names = [
            (Step::Same, "same"),
            (Step::Build, "build"),
            (Step::Post, "post"),
            (Step::PreRelease, "pre_release"),
            (Step::Patch, "patch"),
            (Step::Minor, "minor"),
            (Step::Major, "major"),
            (Step::Epoch, "epoch"),
            (Step::Untellable, "untellable"),
        ];
        for (step, name) in names {
            assert_eq!(step.name(), name);
        }
        assert_eq!(Step::of_number(0), Step::Major);
        assert_eq!(Step::of_number(1), Step::Minor);
        assert_eq!(Step::of_number(2), Step::Patch);
        assert_eq!(Step::of_number(7), Step::Patch);
    }
}
