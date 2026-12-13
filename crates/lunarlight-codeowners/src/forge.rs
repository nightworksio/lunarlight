//! The forges whose CODEOWNERS files are read, and where each looks for one.

use std::fmt;

/// The forge a CODEOWNERS file is written for, which says how each of its
/// lines is read.
///
/// The three read the same file name in three dialects, and a file read in
/// the wrong one gives other owners, or none, without an error.
///
/// `lunarlight-forge` has a `Forge` of its own, for the forges whose API it
/// asks. Both crates are in L2, where neither may use the other, so each
/// keeps its own; they name a forge alike, and
/// `lunarlight_forge::Forge::named(forge.name())` converts this one to that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Forge {
    /// GitHub: gitignore-style patterns, the last matching line deciding a
    /// path's owners.
    GitHub,
    /// GitLab: `fnmatch` patterns in sections, the last matching entry of
    /// each section deciding its owners, and `!` exempting a path from its
    /// section.
    GitLab,
    /// Forgejo, and Gitea, which reads the same: Go regular expressions,
    /// every matching line applying, and `!` applying to each path its
    /// expression does not match.
    Forgejo,
}

// `Forge::named`, the value whose name is the one asked for.
lunarlight_named::named!(Forge);

impl Forge {
    /// Every forge, in the order they are named here.
    pub const ALL: [Self; 3] = [Self::GitHub, Self::GitLab, Self::Forgejo];

    /// The forge's name in lower case, `github`, `gitlab` or `forgejo`: what
    /// a configuration and a vector write.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::GitHub => "github",
            Self::GitLab => "gitlab",
            Self::Forgejo => "forgejo",
        }
    }

    /// Where the forge looks for the file, below the repository's root, in
    /// the order it looks: the first that is there is the one it reads,
    /// and the others are not read at all.
    ///
    /// GitHub looks in `.github/`, the root and `docs/`; GitLab in the
    /// root, `docs/` and `.gitlab/`; Forgejo in the root, `docs/`,
    /// `.gitea/` and `.forgejo/`.
    #[must_use]
    pub const fn places(self) -> &'static [&'static str] {
        match self {
            Self::GitHub => &[".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"],
            Self::GitLab => &["CODEOWNERS", "docs/CODEOWNERS", ".gitlab/CODEOWNERS"],
            Self::Forgejo => &[
                "CODEOWNERS",
                "docs/CODEOWNERS",
                ".gitea/CODEOWNERS",
                ".forgejo/CODEOWNERS",
            ],
        }
    }
}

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
