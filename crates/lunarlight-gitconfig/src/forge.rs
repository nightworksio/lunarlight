//! The forges a repository is kept on, each named once for every component
//! that answers for one.

use std::fmt;

/// A forge a repository is kept on: GitHub, GitLab or Forgejo.
///
/// A component that answers for each forge in its own way, as `codeowners`
/// reads the dialect each writes its CODEOWNERS file in and `forge` asks
/// each one's API, names the forge by this one value. So a forge read from
/// a configuration, or told from a remote's host, is the same value to
/// each of them, and none converts another's by its name. It is here, below
/// them, as the forge a remote points at is what a checkout's config says.
///
/// Each component answers for every forge, so the set is closed and not
/// `non_exhaustive`: a forge added here is one each must answer for, and
/// the compiler names every match that does not yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Forge {
    /// GitHub, a GitHub Enterprise Server or a GHE.com tenant.
    GitHub,
    /// GitLab.com, or a self-managed GitLab.
    GitLab,
    /// Forgejo, such as Codeberg, and Gitea, which Forgejo was forked from
    /// and which reads and answers alike for what is asked of either.
    Forgejo,
}

// `Forge::named`, the value whose name is the one asked for.
lunarlight_named::named!(Forge);

impl Forge {
    /// Every forge, in the order they are named here.
    pub const ALL: [Self; 3] = [Self::GitHub, Self::GitLab, Self::Forgejo];

    /// The forge's name in lower case, `github`, `gitlab` or `forgejo`: what
    /// a configuration and a vector write, in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::GitHub => "github",
            Self::GitLab => "gitlab",
            Self::Forgejo => "forgejo",
        }
    }
}

/// The forge's own spelling of its name: `GitHub`, `GitLab`, `Forgejo`.
impl fmt::Display for Forge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::GitHub => "GitHub",
            Self::GitLab => "GitLab",
            Self::Forgejo => "Forgejo",
        })
    }
}

#[cfg(test)]
mod tests;
