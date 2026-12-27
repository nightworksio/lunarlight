//! Why a text of metrics is not read.

use std::fmt;

use lunarlight_lines::{Ends, Reason, Refusal};

/// Why a text is refused, and where. [`Refusal::at`] is the byte the fault
/// starts at: the token that is wrong, the name given twice, or the first
/// byte past a bound.
pub type Error = Refusal<Kind>;

/// What is wrong with a text of metrics.
///
/// None holds a part of the text: a label may hold anything the program
/// wrote, and an error is the thing most often printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The text has more bytes than are read.
    TooLarge {
        /// The most bytes read.
        most: usize,
    },
    /// The text has more families than are read.
    TooManyFamilies {
        /// The most families read.
        most: usize,
    },
    /// The text has more samples than are read.
    TooManySamples {
        /// The most samples read.
        most: usize,
    },
    /// A sample or an exemplar has more labels than are read.
    TooManyLabels {
        /// The most labels read.
        most: usize,
    },
    /// A name, a value of a label or a help is longer than is read.
    TextTooLong {
        /// The most bytes read.
        most: usize,
    },
    /// The text is not UTF-8.
    NotText,
    /// A line is none of the format's: a name that starts with no letter, a
    /// `{` that is never closed, a space where `OpenMetrics` takes none, or a
    /// blank line in it.
    Syntax,
    /// A `# TYPE` names a type the format does not have.
    UnknownType,
    /// A `# UNIT` names a unit its family's name does not end with, after a
    /// `_`, which `OpenMetrics` asks for.
    Unit,
    /// A sample names no metric: its braces hold labels alone.
    NoName,
    /// A sample names its metric twice.
    NameTwice,
    /// A sample or an exemplar has a label twice, or names its metric as the
    /// label `__name__`.
    RepeatedLabel,
    /// A value is not a number, or is one past the largest double.
    Number,
    /// A timestamp is not one: in the text format, milliseconds as digits
    /// alone, and in `OpenMetrics`, a finite number of seconds.
    Timestamp,
    /// The text does not end with `OpenMetrics`' `# EOF`, so it may have been
    /// cut short.
    NoEnd,
    /// Something follows `OpenMetrics`' `# EOF`.
    AfterEnd,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::TooManyFamilies { .. } => "too_many_families",
            Self::TooManySamples { .. } => "too_many_samples",
            Self::TooManyLabels { .. } => "too_many_labels",
            Self::TextTooLong { .. } => "text_too_long",
            Self::NotText => "not_text",
            Self::Syntax => "syntax",
            Self::UnknownType => "unknown_type",
            Self::Unit => "unit",
            Self::NoName => "no_name",
            Self::NameTwice => "name_twice",
            Self::RepeatedLabel => "repeated_label",
            Self::Number => "number",
            Self::Timestamp => "timestamp",
            Self::NoEnd => "no_end",
            Self::AfterEnd => "after_end",
        }
    }
}

impl Reason for Kind {
    const ENDS: Ends = Ends::Newline;

    fn name(self) -> &'static str {
        Self::name(self)
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { most } => {
                write!(f, "the text is larger than the {most} bytes that are read")
            }
            Self::TooManyFamilies { most } => {
                write!(
                    f,
                    "the text has more families than the {most} that are read"
                )
            }
            Self::TooManySamples { most } => {
                write!(f, "the text has more samples than the {most} that are read")
            }
            Self::TooManyLabels { most } => {
                write!(f, "there are more labels than the {most} that are read")
            }
            Self::TextTooLong { most } => write!(
                f,
                "a name, a value of a label or a help is longer than the {most} bytes that are read"
            ),
            Self::NotText => f.write_str("the text is not UTF-8"),
            Self::Syntax => f.write_str("the line is not written as the format writes one"),
            Self::UnknownType => f.write_str("the format has no metric of this type"),
            Self::Unit => f.write_str("the metric's name does not end with its unit"),
            Self::NoName => f.write_str("the sample names no metric"),
            Self::NameTwice => f.write_str("the sample names its metric twice"),
            Self::RepeatedLabel => f.write_str("a label is given twice"),
            Self::Number => f.write_str("the value is not a number"),
            Self::Timestamp => f.write_str("the timestamp is not one"),
            Self::NoEnd => f.write_str("the text does not end with # EOF"),
            Self::AfterEnd => f.write_str("something follows # EOF"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_name_and_its_sentence() {
        let kinds = [
            (
                Kind::TooLarge { most: 1 },
                "too_large",
                "the text is larger than the 1 bytes that are read",
            ),
            (
                Kind::TooManyFamilies { most: 2 },
                "too_many_families",
                "the text has more families than the 2 that are read",
            ),
            (
                Kind::TooManySamples { most: 3 },
                "too_many_samples",
                "the text has more samples than the 3 that are read",
            ),
            (
                Kind::TooManyLabels { most: 4 },
                "too_many_labels",
                "there are more labels than the 4 that are read",
            ),
            (
                Kind::TextTooLong { most: 5 },
                "text_too_long",
                "a name, a value of a label or a help is longer than the 5 bytes that are read",
            ),
            (Kind::NotText, "not_text", "the text is not UTF-8"),
            (
                Kind::Syntax,
                "syntax",
                "the line is not written as the format writes one",
            ),
            (
                Kind::UnknownType,
                "unknown_type",
                "the format has no metric of this type",
            ),
            (
                Kind::Unit,
                "unit",
                "the metric's name does not end with its unit",
            ),
            (Kind::NoName, "no_name", "the sample names no metric"),
            (
                Kind::NameTwice,
                "name_twice",
                "the sample names its metric twice",
            ),
            (
                Kind::RepeatedLabel,
                "repeated_label",
                "a label is given twice",
            ),
            (Kind::Number, "number", "the value is not a number"),
            (Kind::Timestamp, "timestamp", "the timestamp is not one"),
            (Kind::NoEnd, "no_end", "the text does not end with # EOF"),
            (Kind::AfterEnd, "after_end", "something follows # EOF"),
        ];
        for (kind, name, sentence) in kinds {
            let error = Error::new(kind, "a\nb", 2);
            assert_eq!(error.kind(), name);
            assert_eq!(error.to_string(), format!("line 2: {sentence}"));
        }
    }
}
