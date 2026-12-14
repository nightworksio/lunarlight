//! A pattern a configuration writes for a bot's title, and the package and
//! the versions it takes out of one.
//!
//! [`Bump::read`] knows the forms of the bots most repositories run. A bot
//! it does not know, a team's own or one that writes its titles in another
//! language, is read by a pattern the program that reads the titles lets
//! its configuration write: `deps: {package} {from} -> {to}`. So a pattern
//! reads a title into the same [`Bump`], and the same bump is one whichever
//! reads it.
//!
//! A pattern is held to what a person can write and read back in a
//! configuration file: `{package}`, `{from}` and `{to}` stand for what they
//! name, `*` for any run of characters, and every other character for
//! itself, ASCII letters in either case. A title matches only whole. Where
//! a title could be read more than one way, the pattern's parts take, from
//! the first, the shortest run that lets the rest match: `{package}` the
//! shortest of one character or more, `*` the shortest of any. A version,
//! `{from}` or `{to}`, is the whole run of characters up to white space,
//! never part of one, so `{to}` before a suffix needs the space or the `*`
//! that comes before the suffix. A version is kept as the title writes
//! it, but for a `v` before a digit, as [`Bump::read`] keeps one.
//!
//! The match is a [`Glob`] read over a name, whose wildcards take the same
//! shortest runs, the first first: `*` is its `*`, the package a `?` and
//! the `*` after it, and a version a word, `{to:word}`, the whole run up to
//! white space. None of them is asked of a predicate, so the glob walks
//! the title once, never backtracking, in time in proportion to the
//! pattern's length times the title's, however the pattern is written: a
//! pattern of many `*` against a long title still answers at once. Both
//! are lower-cased as ASCII, which keeps where each character is, so a
//! placeholder takes its run of the title as written. A pattern is held to
//! [`MOST_PATTERN_BYTES`] and a title, as [`Bump::read`] holds it, to
//! [`MOST_TITLE_BYTES`](crate::MOST_TITLE_BYTES).

use std::fmt;

use lunarlight_glob::{Glob, Options};

use crate::Bump;
use crate::title::{MOST_TITLE_BYTES, bare};

/// The most bytes of a pattern: as many as the longest title that is read.
/// A longer one is no pattern a person wrote for a title, and is refused
/// before it is read.
pub const MOST_PATTERN_BYTES: usize = 1024;

/// Why a pattern past [`MOST_PATTERN_BYTES`] is refused.
const TOO_LONG: PatternError = PatternError::TooLong {
    limit: MOST_PATTERN_BYTES,
};

/// The placeholders a pattern names, each as it writes it.
const PLACEHOLDERS: [(Part, &str); 3] = [
    (Part::Package, "package"),
    (Part::From, "from"),
    (Part::To, "to"),
];

/// One part of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    /// This character, an ASCII letter in either case.
    Character(char),
    /// Any run of characters, none included.
    Any,
    /// The package: a run of one character or more.
    Package,
    /// The version it goes from: the whole run of characters up to white
    /// space.
    From,
    /// The version it goes to, as [`Part::From`].
    To,
}

/// How a pattern's glob is read: over a name, so a `/` in a title is a
/// character like any other; with slots for the versions, each a word; and
/// with escapes for the characters a glob would read otherwise.
const OPTIONS: Options = Options::new().segments(false).slots(true).escapes(true);

/// A pattern a bot's title is read by: `{package}` for the package, `{from}`
/// for the version it goes from, `{to}` for the version it goes to, `*` for
/// any run of characters, and every other character for itself, ASCII
/// letters in either case.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BumpPattern {
    written: String,
    glob: Glob,
    /// The part each wildcard of the glob is of, in order.
    wildcards: Vec<Part>,
}

/// Why a text is not a bump pattern.
///
/// It holds no more of the pattern than the name of a placeholder it does
/// not know: a pattern is a configuration's, not a stranger's.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PatternError {
    /// The pattern is longer than `limit` bytes.
    TooLong {
        /// The most bytes a pattern may have.
        limit: usize,
    },
    /// It opens a placeholder with `{` that no `}` closes.
    Unclosed,
    /// It names a placeholder other than `{package}`, `{from}` and `{to}`.
    Unknown {
        /// The name between the braces, as written.
        placeholder: String,
    },
    /// It names `{package}`, `{from}` or `{to}` more than once, so which
    /// of the runs is the one would be a guess.
    Repeated {
        /// The name of the placeholder: `package`, `from` or `to`.
        placeholder: &'static str,
    },
    /// It names no `{package}`, which every bump has.
    NoPackage,
}

impl PatternError {
    /// The error's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::TooLong { .. } => "too_long",
            Self::Unclosed => "unclosed",
            Self::Unknown { .. } => "unknown",
            Self::Repeated { .. } => "repeated",
            Self::NoPackage => "no_package",
        }
    }
}

impl fmt::Display for PatternError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { limit } => write!(f, "a bump pattern is longer than {limit} bytes"),
            Self::Unclosed => f.write_str("a bump pattern closes each {placeholder}"),
            Self::Unknown { placeholder } => write!(
                f,
                "a bump pattern names {{package}}, {{from}} and {{to}}, not {{{placeholder}}}"
            ),
            Self::Repeated { placeholder } => {
                write!(f, "a bump pattern names {{{placeholder}}} once")
            }
            Self::NoPackage => f.write_str("a bump pattern names the package as {package}"),
        }
    }
}

impl std::error::Error for PatternError {}

impl BumpPattern {
    /// The pattern `text` writes.
    ///
    /// # Errors
    ///
    /// [`PatternError::TooLong`] past [`MOST_PATTERN_BYTES`], then the
    /// first of a placeholder [`Unclosed`](PatternError::Unclosed) or
    /// [`Unknown`](PatternError::Unknown) as it is written, then one
    /// [`Repeated`](PatternError::Repeated), `package` before `from` before
    /// `to`, and last [`PatternError::NoPackage`].
    pub fn new(text: &str) -> Result<Self, PatternError> {
        let parts = parts(text)?;
        let (glob, wildcards) = written(&parts);
        // A pattern at its most bytes is a glob of twice as many at most,
        // each character escaped, which is fewer than a glob reads.
        let glob = Glob::with(&glob, OPTIONS).map_err(|_| TOO_LONG)?;
        Ok(Self {
            written: text.to_owned(),
            glob,
            wildcards,
        })
    }

    /// The pattern, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.written
    }

    /// The bump `title` names, where the whole of it matches: the package,
    /// and each version the pattern names. `None` where it does not match,
    /// and for a title past [`MOST_TITLE_BYTES`](crate::MOST_TITLE_BYTES).
    #[must_use]
    pub fn read(&self, title: &str) -> Option<Bump> {
        if title.len() > MOST_TITLE_BYTES {
            return None;
        }
        let lower = title.to_ascii_lowercase();
        let captures = self.glob.captures(&lower)?;
        // Where the package starts and ends: its `?` and the `*` after it.
        let mut package: Option<(usize, usize)> = None;
        let mut from = None;
        let mut to = None;
        for (capture, part) in captures.iter().zip(&self.wildcards) {
            let range = capture.range();
            let version = title.get(range.clone()).map(bare).map(str::to_owned);
            match part {
                Part::Package => {
                    let start = package.map_or(range.start, |(start, _)| start);
                    package = Some((start, range.end));
                }
                Part::From => from = version,
                Part::To => to = version,
                Part::Any | Part::Character(_) => {}
            }
        }
        let (start, end) = package?;
        Some(Bump {
            package: title.get(start..end)?.to_owned(),
            from,
            to,
        })
    }
}

/// The parts `text` writes, each placeholder as it is written.
///
/// # Errors
///
/// As [`BumpPattern::new`] says.
fn parts(text: &str) -> Result<Vec<Part>, PatternError> {
    if text.len() > MOST_PATTERN_BYTES {
        return Err(TOO_LONG);
    }
    let mut parts: Vec<Part> = Vec::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        let part = match character {
            '*' => Part::Any,
            '{' => {
                let (name, after) = characters
                    .as_str()
                    .split_once('}')
                    .ok_or(PatternError::Unclosed)?;
                characters = after.chars();
                PLACEHOLDERS
                    .iter()
                    .find(|(_, written)| *written == name)
                    .map(|(part, _)| *part)
                    .ok_or_else(|| PatternError::Unknown {
                        placeholder: name.to_owned(),
                    })?
            }
            other => Part::Character(other),
        };
        // Two runs of anything side by side match what one does, and
        // take what one does: the first takes none.
        if part != Part::Any || parts.last() != Some(&Part::Any) {
            parts.push(part);
        }
    }
    for (part, placeholder) in PLACEHOLDERS {
        if parts.iter().filter(|held| **held == part).nth(1).is_some() {
            return Err(PatternError::Repeated { placeholder });
        }
    }
    if !parts.contains(&Part::Package) {
        return Err(PatternError::NoPackage);
    }
    Ok(parts)
}

/// The glob `parts` are matched by, and the part each of its wildcards is
/// of: each character lower-cased as ASCII, `?` and `\` escaped, which the
/// glob reads as a wildcard and an escape; the package a `?`, one
/// character, and a `*`, as few more as the rest lets it, but where any run
/// follows it, which takes those; and each version a word of its name.
fn written(parts: &[Part]) -> (String, Vec<Part>) {
    let mut glob = String::new();
    let mut wildcards = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        match part {
            Part::Character(character) => {
                if matches!(character, '?' | '\\') {
                    glob.push('\\');
                }
                glob.push(character.to_ascii_lowercase());
            }
            Part::Any => {
                glob.push('*');
                wildcards.push(Part::Any);
            }
            Part::Package => {
                glob.push('?');
                wildcards.push(Part::Package);
                if parts.get(at.saturating_add(1)) != Some(&Part::Any) {
                    glob.push('*');
                    wildcards.push(Part::Package);
                }
            }
            Part::From => {
                glob.push_str("{from:word}");
                wildcards.push(Part::From);
            }
            Part::To => {
                glob.push_str("{to:word}");
                wildcards.push(Part::To);
            }
        }
    }
    (glob, wildcards)
}

#[cfg(test)]
mod tests;
