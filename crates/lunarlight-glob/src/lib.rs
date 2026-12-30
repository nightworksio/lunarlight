//! Layer 0, base: globs over paths, `*`, `?` and `**`, matched in bounded
//! time, and paths kept below their root.
//!
//! A configuration names files by globs, an ownership file names the paths
//! a team owns by them, and a check of a signed token holds a claim such as
//! `org/repo` to one. Each wants the same few wildcards read the same way.
//!
//! Each is handed globs and paths it did not write, so the matcher has to
//! answer in time it can bound: a glob read with backtracking takes time
//! that grows exponentially with its stars. They are answered here once.
//!
//! - [`Glob`] is a pattern over paths: `*` is any run of characters within a
//!   segment, `?` any one character of a segment, and a segment that is
//!   `**` alone any number of segments, as gitignore reads them. It knows
//!   the directory its paths are in ([`Glob::base`]) and how deep they go
//!   ([`Glob::depth`]), where a walk starts and stops.
//! - [`Options`] say how a glob is read: whether `**` crosses directories,
//!   which a pattern over a claim does not want, whether the glob is kept
//!   below its root, whether it reads classes, escapes and named slots,
//!   whether `?` is a wildcard or itself, and whether a class written
//!   wrongly, or a slot of a form other than `word`, is refused.
//!   [`Options::segments`] reads a glob over a name, a branch or a version,
//!   in which `/` is a character like any other, and [`Limits`] raise or
//!   lower how long a glob may be, and how long two may be that are
//!   compared.
//! - [`Glob::overlaps`] says whether one path matches two globs, worked out
//!   exactly up to a bound on the product of their lengths, past which it
//!   says they do, the cautious answer; and [`Glob::literal_characters`]
//!   how many characters every path a glob matches holds as it writes
//!   them: with [`Glob::is_literal`], how narrow a glob is.
//! - [`Glob::could_match`] says whether some path that begins as a text
//!   does could match, so that a walk passes over a directory that leads to
//!   none. The crate reads no directory itself: it does no I/O, so it runs
//!   wherever its caller does, and a walker asks `could_match` of each
//!   directory before it enters it.
//! - [`Glob::captures`] says what each wildcard took of a path it matches,
//!   each taking as little as the rest of the glob lets it, the first
//!   first, and [`Glob::captures_with`] holds each named slot, such as the
//!   `{locale}` of `lang/{locale}/*.php`, to a predicate the caller gives,
//!   asked with a [`Candidate`]: the text and what of the path follows it.
//!   A file is found where it is, and [`Glob::fill`] writes its place with
//!   another language from what its wildcards took, a slot given a new
//!   value: `docs/{locale}/**` over `docs/en/a/b.md`, with `locale` as
//!   `nl`, writes `docs/nl/a/b.md`. It refuses a text a wildcard would not
//!   take, so the path written is one the glob matches.
//! - [`stays_below`] says whether a path read from a directory stays in it:
//!   relative, parted by `/`, and climbing through no `..`.
//! - [`kept_below`] answers the segments such a path keeps, its empty and
//!   `.` segments passed over, and holds what is kept to the same rule:
//!   `./C:x` is `C:x` without its `.`, a place on a drive, and is refused.
//!   What it answers, joined by `/`, it answers as itself.
//!
//! # What a glob holds
//!
//! `*`, `?` and `**` are the wildcards, and by default nothing else is:
//! `[`, `]`, `{`, `!` and `\` each stand for themselves, so a class, a
//! choice, a negation and an escape are not read.
//!
//! Three options read more, for the formats that need them, and are off
//! unless asked for, so a glob keeps its meaning whoever reads it:
//!
//! - [`Options::classes`] reads `[a-z]` and `[!.]` as `fnmatch` does;
//! - [`Options::escapes`] reads `\*` as a star;
//! - [`Options::slots`] reads `{locale}` as a run the caller names, and
//!   `{to:word}` as the whole run up to white space.
//!
//! One reads less: [`Options::questions`], on unless turned off, reads `?`
//! as itself where it is off.
//!
//! A choice, `{a,b}`, is never read. A path is matched whole and as it is
//! written: segments are parted by `/`, case counts, a leading `.` is a
//! character like any other, and nothing is normalised.
//!
//! A glob holds at most [`MOST_BYTES`] unless the caller's [`Limits`] say
//! otherwise. Matching takes time in proportion to the glob's length times
//! the path's, whatever the glob holds, and for each named slot but a word
//! as many times more as the most bytes the slot takes.
//!
//! # Credentials
//!
//! A glob and a path name files, never a secret, so a glob's `Debug` shows
//! it as it is written. An [`Error`] holds a number at most.
//!
//! ```
//! use lunarlight_glob::{Candidate, Glob, Options};
//!
//! let rust = Glob::new("src/**/*.rs")?;
//! assert!(rust.matches("src/lib.rs"));
//! assert!(rust.matches("src/glob/tests.rs"));
//! assert!(!rust.matches("tests/vectors.rs"));
//! assert_eq!(rust.base(), "src");
//!
//! let claim = Glob::with("org/*", Options::new().deep(false))?;
//! assert!(claim.matches("org/repo"));
//! assert!(!claim.matches("org/repo/fork"));
//!
//! let lang = Glob::with("lang/{locale}/*.php", Options::new().slots(true))?;
//! let known = |locale: Candidate<'_>| ["en", "nl"].contains(&locale.as_str());
//! let found = lang.captures_with("lang/nl/auth.php", known);
//! assert_eq!(found.as_ref().and_then(|found| found.named("locale")), Some("nl"));
//! assert!(lang.captures_with("lang/vendor/auth.php", known).is_none());
//!
//! let docs = Glob::with("docs/{locale}/**", Options::new().slots(true))?;
//! if let Some(found) = docs.captures("docs/en/a/b.md") {
//!     assert_eq!(docs.fill(&found, &[("locale", "nl")])?, "docs/nl/a/b.md");
//! }
//! # Ok::<(), lunarlight_glob::Error>(())
//! ```

#![forbid(unsafe_code)]
// A glob and a path are a stranger's text, and an overflow in a count of
// them panics in a debug build and wraps in a release one. Each sum is
// saturating, as neither can pass the length of a text in memory.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod glob;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(test)]
mod tables;

pub use error::Error;
pub use glob::{
    Candidate, Capture, Captures, Glob, Limits, MOST_BYTES, MOST_PRODUCT, MOST_SLOT, Options,
    Wildcard, kept_below, stays_below,
};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application says
/// why a glob is refused, or a path does not stay below its root, in its
/// reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
