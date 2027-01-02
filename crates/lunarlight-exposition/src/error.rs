//! Why a text of metrics is not read, and why families are not written.

use lunarlight_lines::{Ends, Reason, Refusal};
use lunarlight_said::Message;

use crate::messages;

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

impl Kind {
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLarge { most } => messages::kind_too_large(most),
            Self::TooManyFamilies { most } => messages::kind_too_many_families(most),
            Self::TooManySamples { most } => messages::kind_too_many_samples(most),
            Self::TooManyLabels { most } => messages::kind_too_many_labels(most),
            Self::TextTooLong { most } => messages::kind_text_too_long(most),
            Self::NotText => lunarlight_said::refused::not_utf8().into(),
            Self::Syntax => messages::kind_syntax(),
            Self::UnknownType => messages::kind_unknown_type(),
            Self::Unit => messages::kind_unit(),
            Self::NoName => messages::kind_no_name(),
            Self::NameTwice => messages::kind_name_twice(),
            Self::RepeatedLabel => messages::kind_repeated_label(),
            Self::Number => messages::kind_number(),
            Self::Timestamp => messages::kind_timestamp(),
            Self::NoEnd => messages::kind_no_end(),
            Self::AfterEnd => messages::kind_after_end(),
        }
    }
}

lunarlight_said::says!(Kind);

/// Why families are not written, and which. Each is a family Prometheus'
/// readers refuse, and one refused family makes them take nothing of the
/// whole text, so the program that serves it learns at the first scrape of
/// a test, and not from a server that stopped reading it.
///
/// It holds no name and no label: a label may hold anything the program
/// wrote, and an error is the thing most often printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WriteError {
    kind: WriteKind,
    family: usize,
}

impl WriteError {
    pub(crate) const fn new(kind: WriteKind, family: usize) -> Self {
        Self { kind, family }
    }

    /// What is wrong with the family.
    #[must_use]
    pub const fn reason(self) -> WriteKind {
        self.kind
    }

    /// What is wrong with the family, in `snake_case`: the
    /// [`name`](WriteKind::name) of the [`reason`](Self::reason), the same in
    /// every language.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        self.kind.name()
    }

    /// The family's place in the slice handed to
    /// [`Writing::write`](crate::Writing::write), counted from 0 as the
    /// slice is.
    #[must_use]
    pub const fn family(self) -> usize {
        self.family
    }

    fn message(&self) -> Message<'_> {
        messages::in_family(self.family, &self.kind)
    }
}

lunarlight_said::says!(WriteError);

impl std::error::Error for WriteError {}

/// What is wrong with a family that is not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum WriteKind {
    /// Its name, as the format writes it, is empty: no reader takes a
    /// metric with no name, and in `OpenMetrics` a counter named `_total`
    /// or an info named `_info` has none once its suffix is taken off.
    EmptyName,
    /// A label of a sample or an exemplar is written `__name__`, the label
    /// Prometheus holds a metric's name in, which a reader refuses beside
    /// the name.
    NameLabel,
    /// The family's name is written as an earlier family's, as `a.b` and
    /// `a_b` both are `a_b`: a reader refuses a second `# TYPE` of one
    /// name.
    WrittenAlike,
    /// A label of a sample or an exemplar has no name.
    EmptyLabel,
    /// A sample is a [`Part`](crate::Part) the family's type does not
    /// have, such as a bucket of a gauge.
    ForeignPart,
}

impl WriteKind {
    /// The kind's name, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::EmptyName => "empty_name",
            Self::NameLabel => "name_label",
            Self::WrittenAlike => "written_alike",
            Self::EmptyLabel => "empty_label",
            Self::ForeignPart => "foreign_part",
        }
    }

    fn message(self) -> Message<'static> {
        match self {
            Self::EmptyName => messages::write_kind_empty_name(),
            Self::NameLabel => messages::write_kind_name_label(),
            Self::WrittenAlike => messages::write_kind_written_alike(),
            Self::EmptyLabel => messages::write_kind_empty_label(),
            Self::ForeignPart => messages::write_kind_foreign_part(),
        }
    }
}

lunarlight_said::says!(WriteKind);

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
            // A text that is not UTF-8 is said as every reader says it.
            let id = match name {
                "not_text" => "said.refused.not_utf8".to_owned(),
                _ => format!("exposition.kind.{name}"),
            };
            assert_eq!(lunarlight_said::Says::said(&kind).id(), id);
        }
    }

    #[test]
    fn a_family_not_written_names_its_kind_and_its_place() {
        let kinds = [
            (WriteKind::EmptyName, "empty_name", "the family has no name"),
            (
                WriteKind::NameLabel,
                "name_label",
                "a label is written __name__, which holds the metric's name",
            ),
            (
                WriteKind::WrittenAlike,
                "written_alike",
                "the family's name is written as an earlier family's",
            ),
            (WriteKind::EmptyLabel, "empty_label", "a label has no name"),
            (
                WriteKind::ForeignPart,
                "foreign_part",
                "a sample is a part the family's type does not have",
            ),
        ];
        for (kind, name, sentence) in kinds {
            let error = WriteError::new(kind, 3);
            assert_eq!((error.reason(), error.family()), (kind, 3));
            assert_eq!((error.kind(), kind.name()), (name, name));
            assert_eq!(kind.to_string(), sentence);
            assert_eq!(error.to_string(), format!("family 3: {sentence}"));
            assert_eq!(
                lunarlight_said::Says::said(&kind).id(),
                format!("exposition.write_kind.{name}")
            );
            assert_eq!(
                lunarlight_said::Says::said(&error).id(),
                "exposition.in_family"
            );
        }
    }
}
