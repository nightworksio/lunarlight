//! Layer 1, values: git's config files read as git reads them, with no
//! `git` to run.
//!
//! A program that works in a checkout asks its config what git would: where
//! `origin` points, so that it knows the forge and the repository it is
//! in, and who commits. Running `git config` for that needs git on the
//! machine and a process for each question.
//!
//! Reading the file by hand with an INI reader gets it wrong where git's
//! format is its own: a subsection in quotes is read in its case and a
//! section's name in any, a value goes on past a `\` at its line's end, a
//! `#` inside quotes is text, and a later setting overrides an earlier. So
//! the file is read here, a character at a time as git's own reader reads
//! it, and refused where git refuses it.
//!
//! - [`GitConfig::read`] reads a file's text into its settings, in order:
//!   each [`Entry`] has its section and its key in lower case, its
//!   subsection as written, `[remote "origin"]` and the older
//!   `[remote.origin]` alike, and its value with its quotes, its escapes
//!   and the comments after it read, or none for a name with no `=`, which
//!   git reads as true. A byte order mark before it and a `\r` before a
//!   line end are passed over, as git passes them.
//! - [`GitConfig::get`] and [`GitConfig::all`] reach a setting by the name
//!   git writes, `remote.origin.url`, the section and the key in any case;
//!   `get` answers the last, which git reads. [`GitConfig::subsections`]
//!   names the remotes, the branches or any section's subsections.
//! - Includes are left to the caller: [`GitConfig::includes`] names each
//!   `[include]` and `[includeIf "<condition>"]` path, and
//!   [`GitConfig::with_includes`] puts the config of each file the caller
//!   reads in its place, so a setting after it overrides it as git reads
//!   them. Whether a condition holds, where a path is and how deep to go
//!   are the caller's, which sees the machine this crate does not.
//! - [`GitConfig::remote_url`] is the URL a remote fetches from, the first
//!   `url` of its section, rewritten by the longest `insteadOf` that starts
//!   it, as git rewrites one; [`Remote`] reads from it the host of its
//!   forge and the repository's path there, from a URL and from the shorter
//!   `git@host:owner/name` alike, and keeps no user or password of it.
//! - [`Forge`] names the forge a repository is kept on, GitHub, GitLab or
//!   Forgejo, by one name in every language: each component that answers
//!   for a forge in its own way, as `codeowners` reads each one's dialect
//!   and `forge` asks each one's API, takes this one value.
//! - [`GitConfig::author`] and [`GitConfig::committer`] are who a commit is
//!   by and who makes it: `author.*` or `committer.*` where the config
//!   gives them, else `user.name` and `user.email`. The environment, which
//!   git reads first, is the caller's.
//! - [`git_dir`] reads the `.git` file a linked worktree or a submodule
//!   holds in place of a directory, `gitdir: <path>`, which says where its
//!   config is.
//!
//! Nothing here touches a disk: text goes in and settings come out, and
//! the caller finds and reads each file.
//!
//! # Nothing printed
//!
//! A config holds the URLs of remotes, and a URL may carry a token, as
//! `https://user:token@host/…` does, or a header a config adds to each
//! request, and a subsection is often a URL, as `[url "<base>"]` and
//! `[credential "<url>"]` name one.
//!
//! So a [`GitConfig`] prints how many settings it has, an [`Entry`] its
//! section, its key and how long its subsection and its value are, and an
//! [`Error`] its kind and its place: none of them shows a subsection or a
//! value. A value leaves only through [`Entry::value`] and
//! [`GitConfig::remote_url`], which the caller asks for by name.
//!
//! # Bounds
//!
//! A file is read only within [`Limits`], a mebibyte by default, refused
//! before it is read. What it is read into is linear in it: a header is
//! held once for every setting under it, so a long subsection over many
//! short settings costs its length once. With the `problem` feature, which
//! is off by default, [`Error`] explains itself as a
//! `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_gitconfig::{GitConfig, Limits};
//!
//! let text = "[remote \"origin\"]\n\turl = git@github.com:owner/app.git\n[user]\n\tname = Ada\n";
//! let config = GitConfig::read(text, Limits::new())?;
//! let origin = config.remote("origin").expect("a remote");
//! assert_eq!((origin.host(), origin.path()), ("github.com", "owner/app"));
//! assert_eq!(config.author().name.as_deref(), Some("Ada"));
//! assert_eq!(config.get("REMOTE.origin.URL").and_then(|url| url.value()), Some("git@github.com:owner/app.git"));
//! # Ok::<(), lunarlight_gitconfig::Error>(())
//! ```

#![forbid(unsafe_code)]
// A reader counts bytes and lines, and an overflow there panics in a debug
// build and wraps in a release one. Each sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod config;
mod error;
mod forge;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
mod read;
mod remote;
#[cfg(test)]
mod tables;

pub use config::{Entry, GitConfig, Identity, Include};
pub use error::{Error, Kind};
pub use forge::Forge;
pub use limits::Limits;
pub use remote::{Remote, git_dir};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a file of git's settings is not read into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
