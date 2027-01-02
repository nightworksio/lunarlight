//! Layer 0, base: the forges a repository is kept on, GitHub, GitLab and
//! Forgejo, each one value that every component names a forge by.
//!
//! A component that answers for each forge in its own way, as `codeowners`
//! reads the dialect each writes its CODEOWNERS file in, `forge` asks each
//! one's API and `oauth` signs in to each, names the forge by this one
//! value. So a forge read from a configuration is the same value to each
//! of them, and none converts another's by its name. It is a crate of its
//! own, so that naming a forge brings in nothing but the name.
//!
//! - [`Forge`] is the forge, written as one name in lower case in every
//!   language, `github`, `gitlab` or `forgejo`, and found again by it.
//!
//! ```
//! use lunarlight_forges::Forge;
//!
//! assert_eq!(Forge::named("gitlab"), Some(Forge::GitLab));
//! assert_eq!(Forge::GitLab.name(), "gitlab");
//! assert_eq!(Forge::GitLab.to_string(), "GitLab");
//! ```
//!
//! The names are in this crate's `tables.json`, for every implementation
//! that reads them.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod forge;
#[cfg(test)]
mod tables;

pub use forge::Forge;
