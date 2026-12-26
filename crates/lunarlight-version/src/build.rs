//! Builds of one release, ordered by the number their suffix holds, where
//! the caller says how the suffix is written.
//!
//! `4.0.15-ls123` and `4.0.15-ls124` are one release built twice, and the
//! tag alone does not say which build is the later: `ls` may count builds,
//! and `alpine3` and `alpine4` are two systems a release was built on. Who
//! runs the image knows what its builder writes, so a [`BuildForm`] says
//! it, and builds are ordered by it alone.

use std::fmt;

use crate::MOST_TAG_BYTES;
use crate::number::whole;

/// Where a form's number stands.
const BUILD: &str = "{build}";

/// How a builder writes the suffix of the images it builds: `{build}` for
/// the number that counts the builds, and every other character for itself,
/// in its own case. `ls{build}` is the suffix of `4.0.15-ls123`, and
/// `{build}-alpine` that of `4.0.15-7-alpine`.
///
/// The number is one or more ASCII digits, at most what an unsigned 64-bit
/// integer holds. A suffix written any other way is not of the form, and no
/// order is read from it: a form says what a builder writes, and what it
/// does not cover is not guessed.
///
/// ```
/// use lunarlight_version::{BuildForm, Limits, Standing, Tag};
///
/// let form = BuildForm::new("ls{build}")?;
/// let read = |text| Tag::read(text, &Limits::default()).unwrap();
/// let built = read("4.0.15-ls99");
/// assert_eq!(built.against_built(&read("4.0.15-ls100"), &form), Standing::Earlier);
/// assert_eq!(built.against_built(&read("4.0.15-r100"), &form), Standing::Untellable);
/// # Ok::<(), lunarlight_version::BuildFormError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BuildForm {
    before: String,
    after: String,
}

impl BuildForm {
    /// `written` as the form of a build's suffix, without the hyphen that
    /// stands before a suffix.
    ///
    /// # Errors
    ///
    /// [`BuildFormError::TooLong`] past [`MOST_TAG_BYTES`]; then
    /// [`BuildFormError::NoBuild`] and [`BuildFormError::Repeated`] where it
    /// does not hold `{build}` once, and [`BuildFormError::Syntax`] where it
    /// holds a character no tag has. A form none of whose suffixes a
    /// registry takes would leave every build unordered and say nothing.
    pub fn new(written: &str) -> Result<Self, BuildFormError> {
        if written.len() > MOST_TAG_BYTES {
            return Err(BuildFormError::TooLong {
                limit: MOST_TAG_BYTES,
            });
        }
        let (before, after) = written.split_once(BUILD).ok_or(BuildFormError::NoBuild)?;
        if after.contains(BUILD) {
            return Err(BuildFormError::Repeated);
        }
        let behind = before.len().saturating_add(BUILD.len());
        for (part, start) in [(before, 0), (after, behind)] {
            if let Some(wrong) = part.bytes().position(|byte| !in_tag(byte)) {
                return Err(BuildFormError::Syntax {
                    at: start.saturating_add(wrong),
                });
            }
        }
        Ok(Self {
            before: before.to_owned(),
            after: after.to_owned(),
        })
    }

    /// The number of the build `suffix` names, or `None` where it is not of
    /// this form.
    #[must_use]
    pub fn build(&self, suffix: &str) -> Option<u64> {
        whole(
            suffix
                .strip_prefix(&self.before)?
                .strip_suffix(&self.after)?,
        )
    }
}

/// The form as it was written.
impl fmt::Display for BuildForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{BUILD}{}", self.before, self.after)
    }
}

/// Whether a tag may hold `byte` past its first character.
pub(crate) const fn in_tag(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-')
}

/// Why a text is not the form of a build's suffix.
///
/// Each holds numbers and nothing of the text, so any of them may be
/// printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BuildFormError {
    /// The form is longer than `limit` bytes, which is a whole tag's.
    TooLong {
        /// The most bytes a form may have.
        limit: usize,
    },
    /// It holds no `{build}`, so nothing says where the number is.
    NoBuild,
    /// It holds `{build}` more than once, so which of the numbers counts
    /// the builds would be a guess.
    Repeated,
    /// It holds a character at byte `at` that no tag has.
    Syntax {
        /// Where the character stands, in bytes from the form's start.
        at: usize,
    },
}

impl BuildFormError {
    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLong { .. } => "too_long",
            Self::NoBuild => "no_build",
            Self::Repeated => "repeated",
            Self::Syntax { .. } => "syntax",
        }
    }
}

impl fmt::Display for BuildFormError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { limit } => {
                write!(
                    f,
                    "the form of a build's suffix is longer than {limit} bytes"
                )
            }
            Self::NoBuild => f.write_str("the form of a build's suffix names no {build}"),
            Self::Repeated => {
                f.write_str("the form of a build's suffix names {build} more than once")
            }
            Self::Syntax { at } => write!(
                f,
                "the form of a build's suffix holds a character no tag has at byte {at}"
            ),
        }
    }
}

impl std::error::Error for BuildFormError {}

#[cfg(test)]
mod tests;
