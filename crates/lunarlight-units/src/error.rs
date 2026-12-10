//! Why a text is not a size.

use std::fmt;

/// Why a text is not a size.
///
/// It is the kind of fault and nothing else: it holds nothing of the text,
/// so it may be printed wherever the text may not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The text holds nothing but white space.
    Empty,
    /// The text is longer than any size is written in, and was not read.
    TooLong,
    /// The number is not digits with at most one point between two of
    /// them: no sign, no exponent, no separator of thousands, and no comma
    /// for a point, since `1,500` is a thousand and a half in one language
    /// and one and a half in another.
    Number,
    /// The number has more digits after its point than any unit tells
    /// apart by a byte.
    Places,
    /// A count of bytes has a fraction: a byte is not split.
    PartialByte,
    /// The unit is none this reads. Where it is a slip of a symbol, as
    /// `MBB` is of `MB`, `meant` is that symbol: `named`'s nearest within
    /// its standard budget. It is one of the units' own symbols, so the
    /// error still holds nothing of the text.
    Unit {
        /// The symbol the unit most likely meant, where one is near it.
        meant: Option<&'static str>,
    },
    /// The unit is not written as its symbol, and could mean thousands,
    /// 1024s or bits: `KB`, `kb`, `Mb`, `kib`, or a bare `K` where the
    /// caller has not said what a bare letter means.
    Ambiguous,
    /// The size is more bytes than a signed count of 64 bits holds.
    TooLarge,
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
            Self::Places => "places",
            Self::PartialByte => "partial_byte",
            Self::Unit { .. } => "unit",
            Self::Ambiguous => "ambiguous",
            Self::TooLarge => "too_large",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::Unit { meant: Some(meant) } = self {
            return write!(f, "{}{}", Self::UNIT, Self::meant_says(meant));
        }
        f.write_str(match self {
            Self::Empty => "the text holds no size",
            Self::TooLong => "the text is longer than any size is written in",
            Self::Number => "the number is not digits with at most one point between them",
            Self::Places => "the number has more than 18 digits after its point",
            Self::PartialByte => "a count of bytes has no fraction",
            Self::Unit { .. } => Self::UNIT,
            Self::Ambiguous => {
                "the unit could mean thousands, 1024s or bits: write kB or KiB, MB or MiB, and so on"
            }
            Self::TooLarge => "the size is more than 9223372036854775807 bytes",
        })
    }
}

impl Error {
    /// What [`Error::Unit`] says.
    const UNIT: &str =
        "the unit is none of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB";

    /// What follows the words of [`Error::Unit`] where it names the symbol
    /// the unit most likely meant.
    #[must_use]
    pub fn meant_says(meant: &str) -> String {
        format!("; did you mean `{meant}`?")
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_has_a_kind_and_a_message_without_the_text() {
        for (error, kind, message) in [
            (Error::Empty, "empty", "the text holds no size"),
            (
                Error::TooLong,
                "too_long",
                "the text is longer than any size is written in",
            ),
            (
                Error::Number,
                "number",
                "the number is not digits with at most one point between them",
            ),
            (
                Error::Places,
                "places",
                "the number has more than 18 digits after its point",
            ),
            (
                Error::PartialByte,
                "partial_byte",
                "a count of bytes has no fraction",
            ),
            (
                Error::Unit { meant: None },
                "unit",
                "the unit is none of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB",
            ),
            (
                Error::Ambiguous,
                "ambiguous",
                "the unit could mean thousands, 1024s or bits: write kB or KiB, MB or MiB, and so on",
            ),
            (
                Error::TooLarge,
                "too_large",
                "the size is more than 9223372036854775807 bytes",
            ),
        ] {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), message);
        }
    }

    #[test]
    fn a_unit_there_is_not_names_the_symbol_it_meant() {
        let error = Error::Unit { meant: Some("MB") };
        assert_eq!(error.kind(), "unit");
        assert_eq!(
            error.to_string(),
            "the unit is none of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB; did you mean `MB`?"
        );
    }
}
