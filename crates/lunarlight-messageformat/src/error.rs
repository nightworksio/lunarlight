//! What is wrong with a message, and where.

use std::fmt;

use crate::{Message, Span};

/// Something that is wrong with a message, and where it is in its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageError {
    pub(crate) reason: ErrorKind,
    pub(crate) span: Span,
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
        /// What should, such as "a name".
        expected: &'static str,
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
    /// The key is neither a number nor a plural category.
    BadVariantKey,
    /// The function cannot do what this option asks.
    UnsupportedOperation,
    /// The message calls the application's functions more often than
    /// [`Formatter::MOST_CALLS`](crate::Formatter::MOST_CALLS), and the calls
    /// past it are not made.
    TooManyCalls,
}

/// What is wrong with what a function was asked: any [`ErrorKind`] but a
/// syntax error, which is the reader's alone, and too many calls, which is
/// the formatter's. A function that could answer either would read as the
/// message being unreadable, or as the bound on calls, so it has no way to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum FunctionErrorKind {
    /// The message is longer than [`Message::MOST_BYTES`], or its values than
    /// [`Formatter::MOST_BYTES`](crate::Formatter::MOST_BYTES).
    TooLong,
    /// The message has messages within messages, over [`Message::MOST_DEPTH`] of
    /// them.
    TooDeep,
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
    /// The key is neither a number nor a plural category.
    BadVariantKey,
    /// The function cannot do what this option asks.
    UnsupportedOperation,
}

impl FunctionErrorKind {
    /// Every kind a function answers with, so that a host that reads a
    /// function's answer from names of its own knows each of them.
    pub const ALL: [Self; 15] = [
        Self::TooLong,
        Self::TooDeep,
        Self::VariantKeyMismatch,
        Self::MissingFallbackVariant,
        Self::MissingSelectorAnnotation,
        Self::DuplicateDeclaration,
        Self::DuplicateOptionName,
        Self::DuplicateVariant,
        Self::UnresolvedVariable,
        Self::UnknownFunction,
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
            Self::TooLong => ErrorKind::TooLong,
            Self::TooDeep => ErrorKind::TooDeep,
            Self::VariantKeyMismatch => ErrorKind::VariantKeyMismatch,
            Self::MissingFallbackVariant => ErrorKind::MissingFallbackVariant,
            Self::MissingSelectorAnnotation => ErrorKind::MissingSelectorAnnotation,
            Self::DuplicateDeclaration => ErrorKind::DuplicateDeclaration,
            Self::DuplicateOptionName => ErrorKind::DuplicateOptionName,
            Self::DuplicateVariant => ErrorKind::DuplicateVariant,
            Self::UnresolvedVariable => ErrorKind::UnresolvedVariable,
            Self::UnknownFunction => ErrorKind::UnknownFunction,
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
}

impl From<FunctionErrorKind> for ErrorKind {
    fn from(kind: FunctionErrorKind) -> Self {
        kind.kind()
    }
}

impl fmt::Display for FunctionErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind().fmt(f)
    }
}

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

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words = match self {
            Self::TooDeep => {
                let deepest = Message::MOST_DEPTH;
                return write!(f, "there are over {deepest} messages within each other");
            }
            Self::Syntax { expected } => return write!(f, "{expected} should be here"),
            Self::TooLong => "the message is too long",
            Self::VariantKeyMismatch => "the variant does not have one key for each selector",
            Self::MissingFallbackVariant => "no variant is there for every other value",
            Self::MissingSelectorAnnotation => "nothing says how to choose by this variable",
            Self::DuplicateDeclaration => "the variable was declared or used before",
            Self::DuplicateOptionName => "the option is there twice",
            Self::DuplicateVariant => "another variant has the same keys",
            Self::UnresolvedVariable => "there is no value for the variable",
            Self::UnknownFunction => "there is no such function",
            Self::BadSelector => "nothing can be chosen by this value",
            Self::BadOperand => "the function cannot take this value",
            Self::BadOption => "the function cannot take these options",
            Self::BadVariantKey => "the key is neither a number nor a plural category",
            Self::UnsupportedOperation => "the function cannot do what its options ask",
            Self::TooManyCalls => {
                let most = crate::Formatter::MOST_CALLS;
                return write!(
                    f,
                    "the message calls the application's functions over {most} times"
                );
            }
        };
        f.write_str(words)
    }
}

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

    /// The bytes it is about.
    #[must_use]
    pub fn span(&self) -> Span {
        self.span.clone()
    }
}

impl fmt::Display for MessageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at byte {})", self.reason, self.span.start)
    }
}

impl std::error::Error for MessageError {}

#[cfg(test)]
mod tests;
