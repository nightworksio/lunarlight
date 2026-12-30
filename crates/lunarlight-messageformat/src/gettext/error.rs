//! What is wrong with a `Plural-Forms` header, and why an expression has no
//! value for a count.

use lunarlight_lines::Place;

use super::PluralForms;
use crate::place::HEADER_ENDS;
use crate::{Span, messages};

/// Something that is wrong with a `Plural-Forms` header, and where it is:
/// the [`Place`] of the first byte it is about, and the byte after the
/// last.
///
/// The place is in bytes of the text that was read: the value of the field
/// for [`PluralForms::parse`], and the whole header for
/// [`PluralForms::from_header`]. Its line is counted from 1 at `\n` and
/// `\r\n`, as gettext splits a header into its fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralFormsError {
    pub(crate) reason: PluralFormsErrorKind,
    pub(crate) place: Place,
    /// What is missing has the empty place after the last byte.
    pub(crate) end: usize,
}

/// What is wrong with a header, and the bytes of the text the caller gave
/// that it is about, before the line they are on is counted: reading
/// stops at the first, so its line is counted once, by
/// [`placed`](Self::placed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fault {
    pub(crate) reason: PluralFormsErrorKind,
    pub(crate) span: Span,
}

impl Fault {
    /// The error it is in `text`, which was read.
    pub(crate) fn placed(self, text: &str) -> PluralFormsError {
        PluralFormsError {
            reason: self.reason,
            place: Place::new(text, HEADER_ENDS, self.span.start),
            end: self.span.end,
        }
    }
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
        /// What should.
        expected: PluralFormsExpected,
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

/// What should be at a place of a `Plural-Forms` header, where something else
/// is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum PluralFormsExpected {
    /// The name of a field.
    FieldName,
    /// The sign between a field and its value.
    Equals,
    /// How many forms there are.
    Number,
    /// The sign that ends a field.
    Semicolon,
    /// An operator.
    Operator,
    /// The sign between the two answers of a `?`.
    Colon,
    /// The parenthesis that ends an expression.
    Close,
    /// A number, `n` or an expression.
    Operand,
}

impl PluralFormsExpected {
    /// Every one of them, so that a twin that names them knows each.
    pub const ALL: [Self; 8] = [
        Self::FieldName,
        Self::Equals,
        Self::Number,
        Self::Semicolon,
        Self::Operator,
        Self::Colon,
        Self::Close,
        Self::Operand,
    ];

    /// The name it has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::FieldName => "field_name",
            Self::Equals => "equals",
            Self::Number => "number",
            Self::Semicolon => "semicolon",
            Self::Operator => "operator",
            Self::Colon => "colon",
            Self::Close => "close",
            Self::Operand => "operand",
        }
    }

    const fn message(self) -> lunarlight_said::Message<'static> {
        match self {
            Self::FieldName => messages::plural_forms_expected_field_name(),
            Self::Equals => messages::plural_forms_expected_equals(),
            Self::Number => messages::plural_forms_expected_number(),
            Self::Semicolon => messages::plural_forms_expected_semicolon(),
            Self::Operator => messages::plural_forms_expected_operator(),
            Self::Colon => messages::plural_forms_expected_colon(),
            Self::Close => messages::plural_forms_expected_close(),
            Self::Operand => messages::plural_forms_expected_operand(),
        }
    }
}

lunarlight_said::says!(PluralFormsExpected);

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

impl PluralFormsErrorKind {
    fn message(self) -> lunarlight_said::Message<'static> {
        match self {
            Self::TooLong => messages::plural_forms_too_long(PluralForms::MOST_BYTES),
            Self::TooMany => messages::plural_forms_too_many(PluralForms::MOST_NODES),
            Self::TooDeep => messages::plural_forms_too_deep(PluralForms::MOST_DEPTH),
            Self::TooLarge => messages::plural_forms_too_large(),
            Self::Syntax { expected } => {
                messages::plural_forms_syntax_error(&expected).into_owned()
            }
            Self::FormsOutOfRange => {
                messages::plural_forms_forms_out_of_range(PluralForms::MOST_FORMS)
            }
            Self::UnknownField => messages::plural_forms_unknown_field(),
            Self::DuplicateField => messages::plural_forms_duplicate_field(),
            Self::MissingNplurals => messages::plural_forms_missing_nplurals(),
            Self::MissingPlural => messages::plural_forms_missing_plural(),
        }
    }
}

lunarlight_said::says!(PluralFormsErrorKind);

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

    /// Where it is: its first byte, and the line that byte is on.
    #[must_use]
    pub const fn place(&self) -> Place {
        self.place
    }

    /// The bytes it is about: from its [`place`](Self::place) to the byte
    /// after the last.
    #[must_use]
    pub const fn span(&self) -> Span {
        self.place.offset()..self.end
    }
}

impl PluralFormsError {
    fn message(&self) -> lunarlight_said::Message<'_> {
        lunarlight_lines::on_line(self.place.line(), &self.reason)
    }
}

lunarlight_said::says!(PluralFormsError);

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

impl EvaluationError {
    fn message(self) -> lunarlight_said::Message<'static> {
        match self {
            Self::DivisionByZero => messages::evaluation_division_by_zero(),
            Self::TooDeep => messages::evaluation_too_deep(PluralForms::EVALUATED_DEPTH),
        }
    }
}

lunarlight_said::says!(EvaluationError);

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

impl NotACount {
    fn message(&self) -> lunarlight_said::Message<'static> {
        messages::count(&format!("{:?}", self.text), u64::MAX).into_owned()
    }
}

lunarlight_said::says!(NotACount);

impl std::error::Error for NotACount {}

#[cfg(test)]
mod tests;
