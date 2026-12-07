//! Where an issue or a pull request stands, and which of them a listing
//! asks for.

/// Where an issue or a pull request stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum State {
    /// Open: GitHub's and Forgejo's `open`, GitLab's `opened`, and a GitLab
    /// merge request's `locked`, which it is for the moment it is merged.
    Open,
    /// Closed, and for a pull request not merged.
    Closed,
    /// A pull request merged.
    Merged,
}

impl State {
    /// Its name, in lower case: `open`, `closed` or `merged`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Merged => "merged",
        }
    }
}

/// Which issues or pull requests a listing asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Which {
    /// The open ones.
    Open,
    /// Every one, open or not.
    #[default]
    All,
}

impl Which {
    /// What `state` in the query is, on GitHub and Forgejo and on GitLab.
    pub(crate) const fn state(self, gitlab: bool) -> &'static str {
        match (self, gitlab) {
            (Self::Open, false) => "open",
            (Self::Open, true) => "opened",
            (Self::All, _) => "all",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_is_named_and_asked_for_as_each_forge_writes_it() {
        assert_eq!(State::Open.name(), "open");
        assert_eq!(State::Closed.name(), "closed");
        assert_eq!(State::Merged.name(), "merged");
        assert_eq!(Which::default(), Which::All);
        assert_eq!(Which::Open.state(false), "open");
        assert_eq!(Which::Open.state(true), "opened");
        assert_eq!(Which::All.state(true), "all");
        assert_eq!(Which::All.state(false), "all");
    }
}
