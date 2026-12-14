//! Where each forge looks for its CODEOWNERS file.
//!
//! The forges read the same file name in three dialects, and a file read
//! in the wrong one gives other owners, or none, without an error: GitHub
//! reads gitignore-style patterns, the last matching line deciding a path's
//! owners; GitLab `fnmatch` patterns in sections, the last matching entry
//! of each section deciding its owners, and `!` exempting a path from its
//! section; Forgejo, and Gitea, which reads the same, Go regular
//! expressions, every matching line applying, and `!` applying to each
//! path its expression does not match. The forge is
//! `lunarlight_gitconfig`'s [`Forge`], the one value every component names
//! a forge by.

use lunarlight_gitconfig::Forge;

/// Where `forge` looks for the file, below the repository's root, in the
/// order it looks: the first that is there is the one it reads, and the
/// others are not read at all.
///
/// GitHub looks in `.github/`, the root and `docs/`; GitLab in the root,
/// `docs/` and `.gitlab/`; Forgejo in the root, `docs/`, `.gitea/` and
/// `.forgejo/`.
#[must_use]
pub const fn places(forge: Forge) -> &'static [&'static str] {
    match forge {
        Forge::GitHub => &[".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"],
        Forge::GitLab => &["CODEOWNERS", "docs/CODEOWNERS", ".gitlab/CODEOWNERS"],
        Forge::Forgejo => &[
            "CODEOWNERS",
            "docs/CODEOWNERS",
            ".gitea/CODEOWNERS",
            ".forgejo/CODEOWNERS",
        ],
    }
}

#[cfg(test)]
mod tests;
