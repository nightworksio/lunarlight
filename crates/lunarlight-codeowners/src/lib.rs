//! Layer 2, engines: a CODEOWNERS file read as GitHub, GitLab and Forgejo
//! read it, the owners of a path, and each line the forge skips with its
//! reason.
//!
//! A CODEOWNERS file says who reviews a change to each path, and each forge
//! reads the same file name in its own dialect:
//!
//! - GitHub's patterns follow gitignore and the last matching line wins;
//! - GitLab's are Ruby's `fnmatch` in sections, each section deciding on its
//!   own;
//! - Forgejo's, and Gitea's, are Go regular expressions, every matching line
//!   applying.
//!
//! A tool that asks who owns a path has to read the file as the forge does,
//! or it names owners the forge does not ask. [`Codeowners`] does, for each
//! [`Forge`].
//!
//! - [`Codeowners::read`] reads a file as a forge reads it, into the
//!   [`Rule`]s it reads, GitLab's [`Section`]s, and each line it skips,
//!   [`Skipped`], with its [`Reason`].
//! - [`Codeowners::owners`] gives the rules that decide a path's owners, an
//!   [`Ownership`], and through it each [`Owner`], by kind.
//! - [`Codeowners::write`] writes the file again as its forge read it,
//!   the rules alone, which a caller keeps and reads back to the same
//!   rules and owners.
//! - [`places`] says where each forge looks for the file.
//!
//! A [`Forge`] is `lunarlight_forges`'s, the one value every component
//! names a forge by, so a forge read for one is the forge of each.
//!
//! # As each forge reads it
//!
//! Each dialect is read as the forge's own reading of it is written, not
//! only as its documentation describes it, since the two differ:
//!
//! - **GitHub**: a `/` first or within anchors a pattern at the root, and
//!   otherwise it matches at any depth; `**` is any directories; a `/` last
//!   takes everything within, a last segment `*` only the files directly
//!   within, and any other pattern the path it names and everything within.
//!   An inline `#` begins a comment. A `\` takes a space, a tab, `\`, `#`,
//!   `[` or `]` after it as itself, so `my\ docs/` is one pattern. A line
//!   GitHub does not read is skipped whole: a pattern starting with `!` or
//!   `\#`, one holding another `[` or `\`, and a line naming an owner that
//!   is no `@login`, `@org/team` or email.
//! - **GitLab**: a heading, `[Name]`, `^[Name]` (optional) or `[Name][2]`
//!   (two approvals), opens a section, which may name default owners;
//!   sections of one name, ignoring case, are one. In each section the last
//!   matching entry decides, unless an exemption, `!pattern`, of the section
//!   matches the path; every section applies. An entry with the same pattern
//!   as an earlier one of its section replaces it. Owners are found anywhere
//!   in the rest of the line, a comment included, as GitLab finds them:
//!   `@name`, `@group/subgroup`, `@@role` and email addresses. `\` escapes,
//!   so `path\ with\ spaces/` is one pattern, and `[...]` is a class.
//! - **Forgejo**: a `\` takes the next character into its word and is
//!   dropped, and an unescaped `#` ends the line, so a regular expression's
//!   own escape is written `\\`. The first word is matched between `^` and
//!   `$`, as Go reads it; `!` makes a rule apply to each path it does not
//!   match. Owners are `login` or `org/team`, an `@` before either or not,
//!   and a line naming none is skipped.
//!
//! Whether an owner exists, and may review, is the forge's to say: this
//! reads what the file says.
//!
//! # Bounded
//!
//! A CODEOWNERS file is written by anyone who can push to its branch, so it
//! is read as a stranger's text, within [`Limits`]: a file too long or of
//! too many lines is refused whole, as reading part of one under "the last
//! match wins" gives owners the forge does not; a line too long, with a
//! pattern too long, or naming too many owners is skipped.
//!
//! Every pattern is matched in time linear in the path: GitHub's and
//! GitLab's as `lunarlight_glob` globs, Forgejo's by a regular expression
//! engine that never backtracks.
//!
//! # Credentials
//!
//! A CODEOWNERS file names paths and people, never a secret, so everything
//! here shows what the file says. An owner may be an email address, which
//! is a person's: what a caller prints is the caller's to decide. An
//! [`Error`] holds numbers alone.
//!
//! With the `problem` feature, which is off by default, [`Error`] explains
//! itself as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_codeowners::{Codeowners, Forge};
//!
//! let file = "\
//! *       @global-owner1 @global-owner2
//! *.js    @js-owner #This is an inline comment.
//! /build/logs/ @doctocat
//! !/secret/ @nobody
//! ";
//! let read = Codeowners::read(Forge::GitHub, file)?;
//! let owners = |path| -> Result<Vec<String>, lunarlight_codeowners::Error> {
//!     let ownership = read.owners(path)?;
//!     Ok(ownership.owners().iter().map(|owner| owner.to_string()).collect())
//! };
//! assert_eq!(owners("src/app.js")?, ["@js-owner"]);
//! assert_eq!(owners("README.md")?, ["@global-owner1", "@global-owner2"]);
//! assert_eq!(owners("build/logs/today.log")?, ["@doctocat"]);
//! assert_eq!(read.skipped()[0].line(), 4);
//! assert_eq!(read.skipped()[0].reason().kind(), "negated");
//! # Ok::<(), lunarlight_codeowners::Error>(())
//! ```

#![forbid(unsafe_code)]
// A file and a path are a stranger's text, and an overflow in a count of
// them panics in a debug build and wraps in a release one. Each sum is
// saturating, as none can pass the length of a text in memory.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod file;
mod forge;
mod forgejo;
mod github;
mod gitlab;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod owner;
#[cfg(feature = "problem")]
mod problem;
mod skipped;

pub use error::Error;
pub use file::{Codeowners, Ownership, Rule, Section};
pub use forge::places;
pub use limits::Limits;
pub use owner::Owner;
pub use skipped::{Reason, Skipped};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_forges::Forge;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a file or a line of one is not read into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
