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
//! The match is a table of whether each part matches from each character
//! on, filled from the last part back, so its time is the pattern's parts
//! times the title's characters however the pattern is written: a pattern
//! of many `*` against a long title still answers at once. A pattern is
//! held to [`MOST_PATTERN_BYTES`] and a title, as [`Bump::read`] holds it,
//! to [`MOST_TITLE_BYTES`](crate::MOST_TITLE_BYTES).

use std::fmt;

use crate::Bump;
use crate::title::{MOST_TITLE_BYTES, bare};

/// The most bytes of a pattern: as many as the longest title that is read.
/// A longer one is no pattern a person wrote for a title, and is refused
/// before it is read.
pub const MOST_PATTERN_BYTES: usize = 1024;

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

/// A pattern a bot's title is read by: `{package}` for the package, `{from}`
/// for the version it goes from, `{to}` for the version it goes to, `*` for
/// any run of characters, and every other character for itself, ASCII
/// letters in either case.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BumpPattern {
    written: String,
    parts: Vec<Part>,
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
        if text.len() > MOST_PATTERN_BYTES {
            return Err(PatternError::TooLong {
                limit: MOST_PATTERN_BYTES,
            });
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
        Ok(Self {
            written: text.to_owned(),
            parts,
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
        let text: Vec<char> = title.chars().collect();
        let runs = runs(&text);
        let table = self.table(&text, &runs);
        if !table.first().and_then(|row| row.first()).copied()? {
            return None;
        }
        let mut taken = Taken::default();
        let mut at = 0_usize;
        for (part, after) in self.parts.iter().zip(table.iter().skip(1)) {
            let next = after.iter().copied();
            let end = match part {
                Part::Character(_) => at.checked_add(1),
                Part::Any => next
                    .skip(at)
                    .position(|ok| ok)
                    .and_then(|by| at.checked_add(by)),
                Part::Package => {
                    let from = at.checked_add(1)?;
                    next.skip(from)
                        .position(|ok| ok)
                        .and_then(|by| from.checked_add(by))
                }
                Part::From | Part::To => runs.get(at).copied(),
            }?;
            let run = text.get(at..end).map(String::from_iter);
            match part {
                Part::Package => taken.package = run,
                Part::From => taken.from = run.as_deref().map(bare).map(str::to_owned),
                Part::To => taken.to = run.as_deref().map(bare).map(str::to_owned),
                Part::Character(_) | Part::Any => {}
            }
            at = end;
        }
        Some(Bump {
            package: taken.package?,
            from: taken.from,
            to: taken.to,
        })
    }

    /// Whether the parts from each on match `text` from each character on,
    /// to its end: a row for each part and one after the last, a column for
    /// each character and one after the last.
    fn table(&self, text: &[char], runs: &[usize]) -> Vec<Vec<bool>> {
        let width = text.len().saturating_add(1);
        let mut end = vec![false; width];
        if let Some(last) = end.last_mut() {
            *last = true;
        }
        let mut rows = vec![end];
        for part in self.parts.iter().rev() {
            let after = rows.last().map(Vec::as_slice).unwrap_or_default();
            let matches = |at: Option<usize>| at.and_then(|at| after.get(at)) == Some(&true);
            let mut row = vec![false; width];
            // Whether the parts after this one match from a character after
            // the one this cell is of.
            let mut later = false;
            for (at, cell) in row.iter_mut().enumerate().rev() {
                let here = matches(Some(at));
                *cell = match part {
                    Part::Character(wanted) => {
                        text.get(at)
                            .is_some_and(|held| held.eq_ignore_ascii_case(wanted))
                            && matches(at.checked_add(1))
                    }
                    Part::Any => here || later,
                    Part::Package => later,
                    Part::From | Part::To => runs
                        .get(at)
                        .is_some_and(|end| *end > at && matches(Some(*end))),
                };
                later = later || here;
            }
            rows.push(row);
        }
        rows.reverse();
        rows
    }
}

/// What a pattern's placeholders took from a title.
#[derive(Default)]
struct Taken {
    package: Option<String>,
    from: Option<String>,
    to: Option<String>,
}

/// Where the run of characters other than white space that starts at each
/// character of `text` ends, and one more for its end.
fn runs(text: &[char]) -> Vec<usize> {
    let mut ends = vec![text.len(); text.len().saturating_add(1)];
    for (at, character) in text.iter().enumerate().rev() {
        let end = if character.is_whitespace() {
            at
        } else {
            at.checked_add(1)
                .and_then(|next| ends.get(next))
                .copied()
                .unwrap_or(at)
        };
        if let Some(cell) = ends.get_mut(at) {
            *cell = end;
        }
    }
    ends
}

#[cfg(test)]
mod tests;
