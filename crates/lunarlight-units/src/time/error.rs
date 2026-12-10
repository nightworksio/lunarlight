//! Why a text is not a length of time or a rate.

use std::fmt;

/// Why a text is not a length of time or a rate.
///
/// It is the kind of fault and nothing else: it holds nothing of the text,
/// so it may be printed wherever the text may not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The text holds nothing but white space.
    Empty,
    /// The text is longer than any length of time or rate is written in, and
    /// was not read.
    TooLong,
    /// The number is not decimal digits alone: no sign, no point, no
    /// exponent and no separator. A length of time is a whole number of its
    /// unit, `90m` and not `1.5h`, so that it reads back as it is written.
    Number,
    /// The unit is none this reads, or there is none: a bare number could be
    /// seconds to one program and milliseconds to another. Where it is a
    /// slip of a symbol, as `hh` is of `h`, `meant` is that symbol:
    /// `named`'s nearest within its standard budget. It is one of the
    /// units' own symbols, so the error still holds nothing of the text.
    Unit {
        /// The symbol the unit most likely meant, where one is near it.
        meant: Option<&'static str>,
    },
    /// The unit is a symbol written in another case, which could mean
    /// another length: `M` is a month to some programs and a minute to
    /// others, so only `m` is read, as a minute.
    Ambiguous,
    /// The length of time is more milliseconds than every language holds
    /// as a whole number.
    TooLarge,
    /// The text is no rate: a count, a slash and a unit.
    Rate,
    /// The rate counts none in its time, which allows nothing and divides
    /// its time by nothing.
    Zero,
    /// The rate counts more than a count of 32 bits holds.
    TooMany,
}

impl Error {
    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::Number => "number",
            Self::Unit { .. } => "unit",
            Self::Ambiguous => "ambiguous",
            Self::TooLarge => "too_large",
            Self::Rate => "rate",
            Self::Zero => "zero",
            Self::TooMany => "too_many",
        }
    }

    /// What [`Error::Unit`] says.
    const UNIT: &str = "the unit is none of ms, s, m, h, d and w";
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::Unit { meant: Some(meant) } = self {
            return write!(f, "{}{}", Self::UNIT, crate::Error::meant_says(meant));
        }
        f.write_str(match self {
            Self::Empty => "the text holds no length of time or rate",
            Self::TooLong => "the text is longer than any length of time or rate is written in",
            Self::Number => "the number is not decimal digits alone, with no sign and no point",
            Self::Unit { .. } => Self::UNIT,
            Self::Ambiguous => {
                "the unit is written in another case and could mean another length: write ms, s, m, h, d or w"
            }
            Self::TooLarge => "the length of time is more than 9007199254740991 milliseconds",
            Self::Rate => "a rate is a count, a slash and a unit, as 5/m",
            Self::Zero => "a rate counts at least one",
            Self::TooMany => "a rate counts at most 4294967295",
        })
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_has_a_kind_and_a_message_without_the_text() {
        for (error, kind, message) in [
            (
                Error::Empty,
                "empty",
                "the text holds no length of time or rate",
            ),
            (
                Error::TooLong,
                "too_long",
                "the text is longer than any length of time or rate is written in",
            ),
            (
                Error::Number,
                "number",
                "the number is not decimal digits alone, with no sign and no point",
            ),
            (
                Error::Unit { meant: None },
                "unit",
                "the unit is none of ms, s, m, h, d and w",
            ),
            (
                Error::Ambiguous,
                "ambiguous",
                "the unit is written in another case and could mean another length: write ms, s, m, h, d or w",
            ),
            (
                Error::TooLarge,
                "too_large",
                "the length of time is more than 9007199254740991 milliseconds",
            ),
            (
                Error::Rate,
                "rate",
                "a rate is a count, a slash and a unit, as 5/m",
            ),
            (Error::Zero, "zero", "a rate counts at least one"),
            (
                Error::TooMany,
                "too_many",
                "a rate counts at most 4294967295",
            ),
        ] {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), message);
        }
    }

    #[test]
    fn a_unit_there_is_not_names_the_symbol_it_meant() {
        let error = Error::Unit { meant: Some("h") };
        assert_eq!(error.kind(), "unit");
        assert_eq!(
            error.to_string(),
            "the unit is none of ms, s, m, h, d and w; did you mean `h`?"
        );
    }
}
