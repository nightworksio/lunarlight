//! What is wrong with a `Plural-Forms` header, and why an expression has no
//! value for a count.

use std::fmt;

use super::PluralForms;
use crate::Span;

/// Something that is wrong with a `Plural-Forms` header, and where it is.
///
/// The place is in bytes of the text that was read: the value of the field
/// for [`PluralForms::parse`], and the whole header for
/// [`PluralForms::from_header`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralFormsError {
    pub(crate) reason: PluralFormsErrorKind,
    /// What is missing has the empty place after the last byte.
    pub(crate) span: Span,
}

/// What is wrong with a `Plural-Forms` header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum PluralFormsErrorKind {
    /// The value is longer than [`PluralForms::MOST_BYTES`].
    TooLong,
    /// The expression has more than [`PluralForms::MOST_NODES`] nodes.
    TooMany,
    /// More than [`PluralForms::MOST_DEPTH`] parentheses, `!` and `?` are open
    /// at once.
    TooDeep,
    /// The number is larger than a 64-bit unsigned number can be.
    TooLarge,
    /// Something else should be here.
    Syntax {
        /// What should, such as "an operand".
        expected: &'static str,
    },
    /// `nplurals` is 0, or more than [`PluralForms::MOST_FORMS`].
    FormsOutOfRange,
    /// The field is neither `nplurals` nor `plural`.
    UnknownField,
    /// The field is there twice.
    DuplicateField,
    /// There is no `nplurals`.
    MissingNplurals,
    /// There is no `plural`.
    MissingPlural,
}

impl PluralFormsErrorKind {
    /// The name the kind has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::TooMany => "too_many",
            Self::TooDeep => "too_deep",
            Self::TooLarge => "too_large",
            Self::Syntax { .. } => "syntax_error",
            Self::FormsOutOfRange => "forms_out_of_range",
            Self::UnknownField => "unknown_field",
            Self::DuplicateField => "duplicate_field",
            Self::MissingNplurals => "missing_nplurals",
            Self::MissingPlural => "missing_plural",
        }
    }
}

impl fmt::Display for PluralFormsErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong => write!(
                f,
                "the plural forms are longer than {} bytes",
                PluralForms::MOST_BYTES
            ),
            Self::TooMany => write!(
                f,
                "the expression has more than {} nodes",
                PluralForms::MOST_NODES
            ),
            Self::TooDeep => write!(
                f,
                "more than {} parentheses, `!` and `?` are open at once",
                PluralForms::MOST_DEPTH
            ),
            Self::FormsOutOfRange => {
                write!(f, "nplurals is not from 1 to {}", PluralForms::MOST_FORMS)
            }
            Self::Syntax { expected } => write!(f, "{expected} should be here"),
            Self::TooLarge => f.write_str("the number is too large"),
            Self::UnknownField => f.write_str("the field is neither nplurals nor plural"),
            Self::DuplicateField => f.write_str("the field is there twice"),
            Self::MissingNplurals => f.write_str("nplurals is missing"),
            Self::MissingPlural => f.write_str("plural is missing"),
        }
    }
}

impl PluralFormsError {
    /// What is wrong, in `snake_case`: the [`name`](PluralFormsErrorKind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> PluralFormsErrorKind {
        self.reason
    }

    /// The bytes it is about.
    #[must_use]
    pub fn span(&self) -> Span {
        self.span.clone()
    }
}

impl fmt::Display for PluralFormsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at byte {})", self.reason, self.span.start)
    }
}

impl std::error::Error for PluralFormsError {}

/// Why an expression has no value for a count. gettext then takes the first
/// form, and so does [`PluralForms::form`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum EvaluationError {
    /// A division or a remainder by zero.
    DivisionByZero,
    /// A node that is reached is more than
    /// [`PluralForms::EVALUATED_DEPTH`] deep.
    TooDeep,
}

impl EvaluationError {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::DivisionByZero => "division_by_zero",
            Self::TooDeep => "too_deep",
        }
    }
}

impl fmt::Display for EvaluationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DivisionByZero => f.write_str("the expression divides by zero"),
            Self::TooDeep => write!(
                f,
                "the expression is more than {} nodes deep",
                PluralForms::EVALUATED_DEPTH
            ),
        }
    }
}

impl std::error::Error for EvaluationError {}

/// A text that [`PluralForms::count`] does not read as a count.
///
/// Its message quotes the text as Rust's `{:?}` writes a string, so that a
/// control character in it is seen for what it is, and every language
/// writes the same message for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotACount {
    pub(crate) text: String,
}

impl NotACount {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "not_a_count"
    }

    /// The text that was given.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for NotACount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} is no count: a count is a whole number from 0 to {}, in decimal",
            self.text,
            u64::MAX
        )
    }
}

impl std::error::Error for NotACount {}

#[cfg(test)]
mod tests;
