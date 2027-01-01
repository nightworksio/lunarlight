//! Tags ordered by every number they hold, where the caller says how the
//! tags are written.
//!
//! `4.0.15-ls123` and `4.0.15-ls124` are one release built twice, and the
//! tag alone does not say which build is the later: `ls` may count builds,
//! and `alpine3` and `alpine4` are two systems a release was built on. Nor
//! does `release-0.15.2` say that it is a version, or `5.3.2_v2.1.3-ls496`
//! that it holds two. Who runs the image knows what its builder writes, so
//! a [`TagForm`] says it, and such tags are ordered by it alone.

use std::fmt;

use lunarlight_said::Message;

use crate::messages;
use crate::tag::{numbers, padded};
use crate::{MOST_TAG_BYTES, Standing, Step};

/// Where a form's numbers joined by dots stand.
const VERSION: &str = "{version}";

/// Where a form's number that counts stands.
const BUILD: &str = "{build}";

/// How a builder writes its tags: `{version}` for numbers joined by dots,
/// `{build}` for one number, and every other character for itself, in its
/// own case. A form is that of a whole tag, and not of its end alone, so it
/// names a `{version}`, and each of the two as often as its tags hold one.
/// Two tags of it are ordered by their numbers from the left: the first that differs
/// says which is the later.
///
/// - `V{version}` is the form of `V3.1.4`, and `release-{version}` that of
///   `release-0.15.2`.
/// - `{version}-ls{build}` is that of `4.0.15-ls123`.
/// - `b{version}` is that of `b4567`, a tag of builds alone.
/// - `{version}_v{version}-ls{build}` is that of `5.3.2_v2.1.3-ls496`, and
///   `{version}-r{build}-ls{build}` that of `4.1.5-r0-ls377`.
///
/// A number is one or more ASCII digits, at most what an unsigned 64-bit
/// integer holds. A `v` before a tag that starts with a number is left out,
/// as [`Tag`](crate::Tag) leaves it. A tag written any other way is not of
/// the form, and no order is read from it: a form says what a builder
/// writes, and what it does not cover is not guessed.
///
/// ```
/// use lunarlight_version::{Limits, Standing, Tag, TagForm};
///
/// let form = TagForm::new("{version}_v{version}-ls{build}")?;
/// let read = |text| Tag::read(text, &Limits::default()).unwrap();
/// let held = read("5.3.2_v2.1.3-ls99");
/// assert_eq!(held.against_by(&read("5.3.2_v2.1.3-ls100"), &form), Standing::Earlier);
/// assert_eq!(held.against_by(&read("5.3.2_v2.0.15-ls479"), &form), Standing::Later);
/// assert_eq!(held.against_by(&read("5.3.2-ls100"), &form), Standing::Untellable);
/// # Ok::<(), lunarlight_version::TagFormError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TagForm {
    written: String,
    parts: Vec<Part>,
}

/// One part of a form.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Part {
    /// These characters, each of which a tag may have.
    Text(String),
    /// Numbers joined by dots.
    Version,
    /// One number.
    Build,
}

impl TagForm {
    /// `written` as the form of a tag.
    ///
    /// # Errors
    ///
    /// [`TagFormError::TooLong`] past [`MOST_TAG_BYTES`]; then the first,
    /// from its start, of a character no tag has, which a `{` that opens
    /// neither placeholder is too, [`TagFormError::Syntax`], and of two
    /// numbers nothing parts, [`TagFormError::Ambiguous`]; and last
    /// [`TagFormError::NoVersion`] where it holds no `{version}`, as
    /// `ls{build}` does: it is the form of a suffix, which no whole tag is
    /// of, so every build would stay unordered and nothing would say why.
    pub fn new(written: &str) -> Result<Self, TagFormError> {
        if written.len() > MOST_TAG_BYTES {
            return Err(TagFormError::TooLong {
                limit: MOST_TAG_BYTES,
            });
        }
        let mut parts: Vec<Part> = Vec::new();
        let mut rest = written;
        while !rest.is_empty() {
            let at = written.len().saturating_sub(rest.len());
            let (part, after) = if let Some(after) = rest.strip_prefix(VERSION) {
                (Part::Version, after)
            } else if let Some(after) = rest.strip_prefix(BUILD) {
                (Part::Build, after)
            } else {
                let taken = rest.bytes().take_while(|byte| in_tag(*byte)).count();
                let (text, after) = rest
                    .split_at_checked(taken)
                    .filter(|(text, _)| !text.is_empty())
                    .ok_or(TagFormError::Syntax { at })?;
                (Part::Text(text.to_owned()), after)
            };
            if parts.last().is_some_and(|before| before.runs_into(&part)) {
                return Err(TagFormError::Ambiguous { at });
            }
            parts.push(part);
            rest = after;
        }
        if !parts.contains(&Part::Version) {
            return Err(TagFormError::NoVersion);
        }
        Ok(Self {
            written: written.to_owned(),
            parts,
        })
    }

    /// The form, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.written
    }

    /// The numbers `tag` holds, a list for each placeholder in the form's
    /// order, of one number for a `{build}`, or `None` where it is not of
    /// this form.
    ///
    /// Each character of the tag is looked at once: where a number ends is
    /// never open, as [`new`](Self::new) refuses a form that leaves it so.
    #[must_use]
    pub fn numbers(&self, tag: &str) -> Option<Vec<Vec<u64>>> {
        let bare = tag.strip_prefix('v').unwrap_or(tag);
        let mut rest = match self.parts.first() {
            Some(part) if part.is_number() => bare,
            _ => tag,
        };
        let mut held = Vec::new();
        for part in &self.parts {
            if let Part::Text(text) = part {
                rest = rest.strip_prefix(text.as_str())?;
                continue;
            }
            let dotted = *part == Part::Version;
            let taken = rest
                .bytes()
                .take_while(|byte| byte.is_ascii_digit() || (dotted && *byte == b'.'))
                .count();
            let (number, after) = rest.split_at_checked(taken)?;
            held.push(numbers(number)?);
            rest = after;
        }
        rest.is_empty().then_some(held)
    }

    /// How the tag `one` stands to the tag `two` by the first number that
    /// differs, and how large the step is, or `None` where either is not of
    /// this form. A number of the first `{version}` names the step, and one
    /// of any other placeholder is a build's.
    pub(crate) fn between(&self, one: &str, two: &str) -> Option<(Standing, Step)> {
        let (one, two) = (self.numbers(one)?, self.numbers(two)?);
        let version = self
            .parts
            .iter()
            .filter(|part| part.is_number())
            .position(|part| *part == Part::Version);
        for (place, (one, two)) in one.iter().zip(&two).enumerate() {
            let differs = padded(one, two)
                .enumerate()
                .find(|(_, (one, two))| one != two);
            if let Some((index, (one, two))) = differs {
                let step = if version == Some(place) {
                    Step::of_number(index)
                } else {
                    Step::Build
                };
                return Some((Standing::from(one.cmp(&two)), step));
            }
        }
        Some((Standing::Same, Step::Same))
    }
}

impl Part {
    /// Whether it stands for a number, or for several.
    const fn is_number(&self) -> bool {
        matches!(self, Self::Version | Self::Build)
    }

    /// Whether `after`, right behind it, leaves open where a number of the
    /// two ends, as in `{build}0`, whose own `0` reads as the number's.
    fn runs_into(&self, after: &Self) -> bool {
        match (self, after) {
            (Self::Text(text), _) => text.ends_with(|last: char| last.is_ascii_digit()),
            (Self::Build, Self::Text(text)) => {
                text.starts_with(|first: char| first.is_ascii_digit())
            }
            (Self::Version, Self::Text(text)) => {
                text.starts_with(|first: char| first.is_ascii_digit() || first == '.')
            }
            _ => true,
        }
    }
}

/// The form as it was written.
impl fmt::Display for TagForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written)
    }
}

/// Whether a tag may hold `byte` past its first character.
pub(crate) const fn in_tag(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-')
}

/// Why a text is not the form of a tag.
///
/// Each holds numbers and nothing of the text, so any of them may be
/// printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TagFormError {
    /// The form is longer than `limit` bytes, which is a whole tag's.
    TooLong {
        /// The most bytes a form may have.
        limit: usize,
    },
    /// It holds no `{version}`, so it is the form of no whole tag: that of a
    /// suffix, as `ls{build}` is, or of none.
    NoVersion,
    /// What meets at byte `at` are two numbers, or a number and a digit or
    /// a dot, with nothing between them that says where the first ends.
    Ambiguous {
        /// Where the second of the two starts, in bytes from the form's
        /// start.
        at: usize,
    },
    /// It holds a character at byte `at` that no tag has.
    Syntax {
        /// Where the character stands, in bytes from the form's start.
        at: usize,
    },
}

impl TagFormError {
    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLong { .. } => "too_long",
            Self::NoVersion => "no_version",
            Self::Ambiguous { .. } => "ambiguous",
            Self::Syntax { .. } => "syntax",
        }
    }
}

impl TagFormError {
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLong { limit } => messages::form_too_long(limit),
            Self::NoVersion => messages::form_no_version(),
            Self::Ambiguous { at } => messages::form_ambiguous(at),
            Self::Syntax { at } => messages::form_syntax(at),
        }
    }
}

lunarlight_said::says!(TagFormError);

impl std::error::Error for TagFormError {}

#[cfg(test)]
mod tests;
