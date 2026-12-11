//! Layer 0, base: globs over paths, `*`, `?` and `**`, matched in bounded
//! time, and paths kept below their root.
//!
//! A configuration names files by globs, an ownership file names the paths
//! a team owns by them, and a check of a signed token holds a claim such as
//! `org/repo` to one. Each wants the same few wildcards read the same way,
//! and each is handed globs and paths it did not write, so the matcher has
//! to answer in time it can bound: a glob read with backtracking takes time
//! that grows exponentially with its stars. They are answered here once.
//!
//! - [`Glob`] is a pattern over paths: `*` is any run of characters within a
//!   segment, `?` any one character of a segment, and a segment that is
//!   `**` alone any number of segments, as gitignore reads them. It knows
//!   the directory its paths are in ([`Glob::base`]) and how deep they go
//!   ([`Glob::depth`]), where a walk starts and stops.
//! - [`Options`] say how a glob is read: whether `**` crosses directories,
//!   which a pattern over a claim does not want, whether the glob is kept
//!   below its root, whether it reads classes and escapes, and whether a
//!   class written wrongly is refused. [`Options::segments`] reads a glob
//!   over a name, a branch or a version, in which `/` is a character like
//!   any other, and [`Limits`] raise or lower how long a glob may be, and
//!   how long two may be that are compared.
//! - [`Glob::overlaps`] says whether one path matches two globs, worked out
//!   exactly up to a bound on the product of their lengths, past which it
//!   says they do, the cautious answer; and [`Glob::literal_characters`]
//!   how many characters every path a glob matches holds as it writes
//!   them: with [`Glob::is_literal`], how narrow a glob is.
//! - [`stays_below`] says whether a path read from a directory stays in it:
//!   relative, parted by `/`, and climbing through no `..`.
//!
//! # What a glob holds
//!
//! `*`, `?` and `**` are the wildcards, and by default nothing else is:
//! `[`, `]`, `{`, `!` and `\` each stand for themselves, so a class, a
//! choice, a negation and an escape are not read. Two options read more, for
//! the formats that need them, and are off unless asked for, so a glob
//! keeps its meaning whoever reads it: [`Options::classes`] reads `[a-z]` and
//! `[!.]` as `fnmatch` does, and [`Options::escapes`] reads `\*` as a star.
//! A choice, `{a,b}`, is never read. A path is matched whole and as it is
//! written: segments are parted by `/`, case counts, a leading `.` is a
//! character like any other, and nothing is normalised. A glob holds at most
//! [`MOST_BYTES`] unless the caller's [`Limits`] say otherwise, and matching
//! takes time in proportion to the glob's length times the path's, whatever
//! the glob holds.
//!
//! # Credentials
//!
//! A glob and a path name files, never a secret, so a glob's `Debug` shows
//! it as it is written. An [`Error`] holds a number at most.
//!
//! ```
//! use lunarlight_glob::{Glob, Options};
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
//! # Ok::<(), lunarlight_glob::Error>(())
//! ```

#![forbid(unsafe_code)]
// A glob and a path are a stranger's text, and an overflow in a count of
// them panics in a debug build and wraps in a release one. Each sum is
// saturating, as neither can pass the length of a text in memory.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod glob;

pub use error::Error;
pub use glob::{Glob, Limits, MOST_BYTES, MOST_PRODUCT, Options, stays_below};
