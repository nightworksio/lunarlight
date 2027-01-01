//! What is wrong with a message, and where.

use lunarlight_lines::Place;

use crate::place::Starts;
use crate::{Message, Span, messages};

/// Something that is wrong with a message, and where it is in its text: the
/// [`Place`] of its first byte, and the byte after the last.
///
/// A place is the byte and its line, as every reader's error says where it
/// is. The end is beside it because an error here is about a part of a
/// message, which a mark under the message shows whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageError {
    pub(crate) reason: ErrorKind,
    pub(crate) place: Place,
    pub(crate) end: usize,
}

/// What is wrong with a message.
///
/// The first three and the six after them are found when a message is read,
/// and the others when it is formatted. Most have the names MF2 gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The message is longer than [`Message::MOST_BYTES`], or its values than
    /// [`Formatter::MOST_BYTES`](crate::Formatter::MOST_BYTES).
    TooLong,
    /// The message has messages within messages, over [`Message::MOST_DEPTH`] of
    /// them.
    TooDeep,
    /// Something else should be here.
    Syntax {
        /// What should.
        expected: Expected,
    },
    /// The variant has more keys than there are selectors, or fewer.
    VariantKeyMismatch,
    /// No variant is there for every value: `*`, or `other`.
    MissingFallbackVariant,
    /// Nothing says how to choose by this variable.
    MissingSelectorAnnotation,
    /// The variable is declared twice, or after it was used.
    DuplicateDeclaration,
    /// The option is there twice.
    DuplicateOptionName,
    /// Two variants have the same keys.
    DuplicateVariant,
    /// There is no value for the variable.
    UnresolvedVariable,
    /// There is no such function.
    UnknownFunction,
    /// Nothing can be chosen by this value.
    BadSelector,
    /// The function cannot take this value.
    BadOperand,
    /// The function cannot take this option, or needs one that is not there.
    BadOption,
    /// The key is none the selector chooses by, as a key that is neither a
    /// number nor a plural category is none a number chooses by.
    BadVariantKey,
    /// The function cannot do what this option asks.
    UnsupportedOperation,
    /// The message calls the application's functions more often than
    /// [`Formatter::MOST_CALLS`](crate::Formatter::MOST_CALLS), and the calls
    /// past it are not made.
    TooManyCalls,
}

/// What should be at a place of a message, where something else is.
///
/// The first ten are ICU `MessageFormat` 1's, whose [`Close`](Self::Close) MF2
/// has too, and the others are MF2's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Expected {
    /// The name of an argument.
    ArgumentName,
    /// A comma, or the brace that ends an argument.
    CommaOrClose,
    /// The type of an argument.
    Type,
    /// A comma, and the cases of a `plural` or a `select`.
    CommaAndCases,
    /// `plural` or `select`, where the older `choice` is.
    PluralOrSelect,
    /// The offset of a `plural`.
    NumberUnderHundred,
    /// The number after the `=` of a case.
    Number,
    /// A case, or the brace that ends the cases.
    CaseOrClose,
    /// The message of a case.
    Nested,
    /// The brace that ends an argument or an expression.
    Close,
    /// The end of the message.
    End,
    /// A declaration, or the pattern after the last one.
    DeclarationOrPattern,
    /// A variable.
    Variable,
    /// White space.
    Space,
    /// The sign between a name and its value.
    Equals,
    /// An expression.
    Expression,
    /// White space, and a selector after it.
    SpaceAndVariable,
    /// White space, and the first variant after it.
    SpaceAndVariant,
    /// White space and another key, or the pattern of the variant.
    SpaceOrPattern,
    /// A backslash before this character, or another character.
    Escape,
    /// The braces that end a quoted pattern.
    ClosePattern,
    /// A function.
    Function,
    /// A name.
    Name,
    /// A value.
    Value,
    /// The sign that ends a quoted literal.
    CloseQuote,
}

impl Expected {
    /// Every one of them, so that a twin that names them knows each.
    pub const ALL: [Self; 25] = [
        Self::ArgumentName,
        Self::CommaOrClose,
        Self::Type,
        Self::CommaAndCases,
        Self::PluralOrSelect,
        Self::NumberUnderHundred,
        Self::Number,
        Self::CaseOrClose,
        Self::Nested,
        Self::Close,
        Self::End,
        Self::DeclarationOrPattern,
        Self::Variable,
        Self::Space,
        Self::Equals,
        Self::Expression,
        Self::SpaceAndVariable,
        Self::SpaceAndVariant,
        Self::SpaceOrPattern,
        Self::Escape,
        Self::ClosePattern,
        Self::Function,
        Self::Name,
        Self::Value,
        Self::CloseQuote,
    ];

    /// The name it has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ArgumentName => "argument_name",
            Self::CommaOrClose => "comma_or_close",
            Self::Type => "type",
            Self::CommaAndCases => "comma_and_cases",
            Self::PluralOrSelect => "plural_or_select",
            Self::NumberUnderHundred => "number_under_hundred",
            Self::Number => "number",
            Self::CaseOrClose => "case_or_close",
            Self::Nested => "nested",
            Self::Close => "close",
            Self::End => "end",
            Self::DeclarationOrPattern => "declaration_or_pattern",
            Self::Variable => "variable",
            Self::Space => "space",
            Self::Equals => "equals",
            Self::Expression => "expression",
            Self::SpaceAndVariable => "space_and_variable",
            Self::SpaceAndVariant => "space_and_variant",
            Self::SpaceOrPattern => "space_or_pattern",
            Self::Escape => "escape",
            Self::ClosePattern => "close_pattern",
            Self::Function => "function",
            Self::Name => "name",
            Self::Value => "value",
            Self::CloseQuote => "close_quote",
        }
    }

    const fn message(self) -> lunarlight_said::Message<'static> {
        match self {
            Self::ArgumentName => messages::expected_argument_name(),
            Self::CommaOrClose => messages::expected_comma_or_close(),
            Self::Type => messages::expected_type(),
            Self::CommaAndCases => messages::expected_comma_and_cases(),
            Self::PluralOrSelect => messages::expected_plural_or_select(),
            Self::NumberUnderHundred => messages::expected_number_under_hundred(),
            Self::Number => messages::expected_number(),
            Self::CaseOrClose => messages::expected_case_or_close(),
            Self::Nested => messages::expected_nested(),
            Self::Close => messages::expected_close(),
            Self::End => messages::expected_end(),
            Self::DeclarationOrPattern => messages::expected_declaration_or_pattern(),
            Self::Variable => messages::expected_variable(),
            Self::Space => messages::expected_space(),
            Self::Equals => messages::expected_equals(),
            Self::Expression => messages::expected_expression(),
            Self::SpaceAndVariable => messages::expected_space_and_variable(),
            Self::SpaceAndVariant => messages::expected_space_and_variant(),
            Self::SpaceOrPattern => messages::expected_space_or_pattern(),
            Self::Escape => messages::expected_escape(),
            Self::ClosePattern => messages::expected_close_pattern(),
            Self::Function => messages::expected_function(),
            Self::Name => messages::expected_name(),
            Self::Value => messages::expected_value(),
            Self::CloseQuote => messages::expected_close_quote(),
        }
    }
}

lunarlight_said::says!(Expected);

/// What is wrong with what a function was asked, by MF2's names for the
/// errors of a function: the value, an option, the value as a selector, a
/// key of a variant, or what is asked of it at all.
///
/// The other kinds of [`ErrorKind`] are the reader's, which says a message
/// cannot be read, and the formatter's, which says a value or a function is
/// not there or that a message calls too often. A function has no way to say
/// either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum FunctionErrorKind {
    /// Nothing can be chosen by this value.
    BadSelector,
    /// The function cannot take this value.
    BadOperand,
    /// The function cannot take this option, or needs one that is not there.
    BadOption,
    /// The key is none the selector chooses by.
    BadVariantKey,
    /// The function cannot do what this option asks.
    UnsupportedOperation,
}

impl FunctionErrorKind {
    /// Every kind a function answers with, so that a host that reads a
    /// function's answer from names of its own knows each of them.
    pub const ALL: [Self; 5] = [
        Self::BadSelector,
        Self::BadOperand,
        Self::BadOption,
        Self::BadVariantKey,
        Self::UnsupportedOperation,
    ];

    /// The kind of error it is in a message.
    #[must_use]
    pub const fn kind(self) -> ErrorKind {
        match self {
            Self::BadSelector => ErrorKind::BadSelector,
            Self::BadOperand => ErrorKind::BadOperand,
            Self::BadOption => ErrorKind::BadOption,
            Self::BadVariantKey => ErrorKind::BadVariantKey,
            Self::UnsupportedOperation => ErrorKind::UnsupportedOperation,
        }
    }

    /// The name the kind has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.kind().name()
    }

    /// The kind named `name`, as a host's function answers it.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

impl From<FunctionErrorKind> for ErrorKind {
    fn from(kind: FunctionErrorKind) -> Self {
        kind.kind()
    }
}

impl FunctionErrorKind {
    fn message(self) -> lunarlight_said::Message<'static> {
        self.kind().message()
    }
}

lunarlight_said::says!(FunctionErrorKind);

impl ErrorKind {
    /// The name the kind has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::TooDeep => "too_deep",
            Self::Syntax { .. } => "syntax_error",
            Self::VariantKeyMismatch => "variant_key_mismatch",
            Self::MissingFallbackVariant => "missing_fallback_variant",
            Self::MissingSelectorAnnotation => "missing_selector_annotation",
            Self::DuplicateDeclaration => "duplicate_declaration",
            Self::DuplicateOptionName => "duplicate_option_name",
            Self::DuplicateVariant => "duplicate_variant",
            Self::UnresolvedVariable => "unresolved_variable",
            Self::UnknownFunction => "unknown_function",
            Self::BadSelector => "bad_selector",
            Self::BadOperand => "bad_operand",
            Self::BadOption => "bad_option",
            Self::BadVariantKey => "bad_variant_key",
            Self::UnsupportedOperation => "unsupported_operation",
            Self::TooManyCalls => "too_many_calls",
        }
    }
}

impl ErrorKind {
    pub(crate) fn message(self) -> lunarlight_said::Message<'static> {
        match self {
            Self::TooLong => messages::kind_too_long(),
            Self::TooDeep => messages::kind_too_deep(Message::MOST_DEPTH),
            Self::Syntax { expected } => messages::kind_syntax_error(&expected).into_owned(),
            Self::VariantKeyMismatch => messages::kind_variant_key_mismatch(),
            Self::MissingFallbackVariant => messages::kind_missing_fallback_variant(),
            Self::MissingSelectorAnnotation => messages::kind_missing_selector_annotation(),
            Self::DuplicateDeclaration => messages::kind_duplicate_declaration(),
            Self::DuplicateOptionName => messages::kind_duplicate_option_name(),
            Self::DuplicateVariant => messages::kind_duplicate_variant(),
            Self::UnresolvedVariable => messages::kind_unresolved_variable(),
            Self::UnknownFunction => messages::kind_unknown_function(),
            Self::BadSelector => messages::kind_bad_selector(),
            Self::BadOperand => messages::kind_bad_operand(),
            Self::BadOption => messages::kind_bad_option(),
            Self::BadVariantKey => messages::kind_bad_variant_key(),
            Self::UnsupportedOperation => messages::kind_unsupported_operation(),
            Self::TooManyCalls => messages::kind_too_many_calls(crate::Formatter::MOST_CALLS),
        }
    }
}

lunarlight_said::says!(ErrorKind);

impl MessageError {
    /// What is wrong, in `snake_case`: the [`name`](ErrorKind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> ErrorKind {
        self.reason
    }

    /// Where it is: its first byte, and the line that byte is on, counted
    /// from 1 at `\n`, `\r\n` and a lone `\r`.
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

impl MessageError {
    /// The error `reason` about the bytes `span` of the message whose lines
    /// start at `starts`.
    pub(crate) fn new(reason: ErrorKind, span: &Span, starts: &Starts) -> Self {
        Self {
            reason,
            place: starts.place(span.start),
            end: span.end,
        }
    }

    pub(crate) fn message(&self) -> lunarlight_said::Message<'_> {
        lunarlight_lines::on_line(self.place.line(), &self.reason)
    }
}

lunarlight_said::says!(MessageError);

impl std::error::Error for MessageError {}

#[cfg(test)]
mod tests;
