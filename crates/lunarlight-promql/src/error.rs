//! Why a query is refused, or not answered.

use std::fmt;

use crate::samples::SamplesError;

/// What is wrong with a query, or with answering it.
///
/// None holds a part of the query or of a sample: a label may hold
/// anything, and an error is the thing most often printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The query has more bytes than are read.
    TooLong {
        /// The most bytes read.
        most: usize,
    },
    /// Its expressions nest deeper than is read.
    TooDeep {
        /// The deepest nesting read.
        most: usize,
    },
    /// The query is not written as the language writes one.
    Syntax,
    /// A number is not one, or is past the largest double.
    Number,
    /// A length of time is not one, is not more than none where it has to
    /// be, or is longer than some 292 years.
    Duration,
    /// A text between quotes is never closed, has an escape the language
    /// does not, or is not UTF-8 once its escapes are read.
    Text,
    /// No function has this name.
    UnknownFunction,
    /// A part of the language that Prometheus has as an experiment, which is
    /// not read.
    Experimental {
        /// Its name, as the language writes it.
        name: &'static str,
    },
    /// An operand or an argument is of another type than it has to be.
    Type,
    /// A function or an aggregation has too many arguments, or too few.
    Arguments,
    /// A selector would select every series, or names its metric twice.
    Selector,
    /// An `offset`, an `@`, a range, `anchored` or `smoothed` stands where
    /// it means nothing, or is given twice.
    Modifier,
    /// `bool`, `on`, `ignoring`, `group_left` or `group_right` stands with
    /// an operator or between operands it means nothing to, or two scalars
    /// are compared without `bool`.
    Matching,
    /// A label's name is empty.
    Label,
    /// A regular expression is not one of RE2's.
    Regex,
    /// A regular expression compiles to more memory than it may take.
    RegexTooLarge {
        /// The most bytes it may take.
        most: usize,
    },
    /// The query has more regular expressions than are read.
    TooManyRegexes {
        /// The most read.
        most: usize,
    },
    /// The end is before the start, or the steps have no length.
    Range,
    /// There are more steps than are answered.
    TooManySteps {
        /// The most steps answered.
        most: usize,
    },
    /// A selector or an answer has more series than it may.
    TooManySeries {
        /// The most series.
        most: usize,
    },
    /// The query reads or works out more samples than it may.
    TooManySamples {
        /// The most samples.
        most: usize,
    },
    /// The query looks at more samples in its windows than it may.
    TooManyReads {
        /// The most samples looked at.
        most: usize,
    },
    /// The query's regular expressions read more of its labels than they may.
    TooMuchWork {
        /// The most bytes read, as [`Limits::work`](crate::Limits::work)
        /// counts them.
        most: usize,
    },
    /// The query took longer than it may.
    TimedOut,
    /// Two series of an answer have the same labels, as two do whose names
    /// a function dropped.
    SameLabels,
    /// Several series on the side of an operator that may have one alone
    /// have the labels that are matched.
    ManyToMany,
    /// Several series match one, and no `group_left` or `group_right` says
    /// that they may, or the labels it takes over tell them not apart.
    MultipleMatches,
    /// The number `topk` or `bottomk` keeps is no number, or is past every
    /// whole one.
    Parameter,
    /// `anchored` or `smoothed` is on the range of a function that cannot
    /// use the samples outside it.
    Extended,
    /// The samples could not be read.
    Samples(SamplesError),
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLong { .. } => "too_long",
            Self::TooDeep { .. } => "too_deep",
            Self::Syntax => "syntax",
            Self::Number => "number",
            Self::Duration => "duration",
            Self::Text => "text",
            Self::UnknownFunction => "unknown_function",
            Self::Experimental { .. } => "experimental",
            Self::Type => "type",
            Self::Arguments => "arguments",
            Self::Selector => "selector",
            Self::Modifier => "modifier",
            Self::Matching => "matching",
            Self::Label => "label",
            Self::Regex => "regex",
            Self::RegexTooLarge { .. } => "regex_too_large",
            Self::TooManyRegexes { .. } => "too_many_regexes",
            Self::Range => "range",
            Self::TooManySteps { .. } => "too_many_steps",
            Self::TooManySeries { .. } => "too_many_series",
            Self::TooManySamples { .. } => "too_many_samples",
            Self::TooManyReads { .. } => "too_many_reads",
            Self::TooMuchWork { .. } => "too_much_work",
            Self::TimedOut => "timed_out",
            Self::SameLabels => "same_labels",
            Self::ManyToMany => "many_to_many",
            Self::MultipleMatches => "multiple_matches",
            Self::Parameter => "parameter",
            Self::Extended => "extended",
            Self::Samples(_) => "samples",
        }
    }

    /// Whether the query itself is refused, before anything is read for it.
    #[must_use]
    pub const fn is_of_query(self) -> bool {
        !matches!(
            self,
            Self::TooManySeries { .. }
                | Self::TooManySamples { .. }
                | Self::TooManyReads { .. }
                | Self::TooMuchWork { .. }
                | Self::TimedOut
                | Self::SameLabels
                | Self::ManyToMany
                | Self::MultipleMatches
                | Self::Parameter
                | Self::Extended
                | Self::Samples(_)
        )
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sentence = match self {
            Self::TooLong { most } => {
                return write!(f, "the query is longer than the {most} bytes that are read");
            }
            Self::TooDeep { most } => {
                return write!(
                    f,
                    "the query nests deeper than the {most} levels that are read"
                );
            }
            Self::Experimental { name } => {
                return write!(f, "{name} is experimental in Prometheus and is not read");
            }
            Self::RegexTooLarge { most } => {
                return write!(
                    f,
                    "a regular expression compiles to more than the {most} bytes it may take"
                );
            }
            Self::TooManyRegexes { most } => {
                return write!(
                    f,
                    "the query has more regular expressions than the {most} that are read"
                );
            }
            Self::TooManySteps { most } => {
                return write!(
                    f,
                    "the query has more steps than the {most} that are answered"
                );
            }
            Self::TooManySeries { most } => {
                return write!(f, "the query has more series than the {most} it may");
            }
            Self::TooManySamples { most } => {
                return write!(f, "the query needs more samples than the {most} it may");
            }
            Self::TooManyReads { most } => {
                return write!(
                    f,
                    "the query looks at more samples in its windows than the {most} it may"
                );
            }
            Self::TooMuchWork { most } => {
                return write!(
                    f,
                    "the query's regular expressions read more bytes of labels than the {most} \
                     they may"
                );
            }
            Self::Samples(error) => return fmt::Display::fmt(error, f),
            Self::Syntax => "the query is not PromQL here",
            Self::Number => "the number is not one",
            Self::Duration => "the length of time is not one that is read here",
            Self::Text => "the text between quotes is not one",
            Self::UnknownFunction => "no function has this name",
            Self::Type => "the expression is of another type than is wanted here",
            Self::Arguments => "the number of arguments is another than is wanted",
            Self::Selector => {
                "the selector names its metric twice, or would select every series there is"
            }
            Self::Modifier => "the modifier means nothing here, or is given twice",
            Self::Matching => "the operator is not used between such operands in this way",
            Self::Label => "the label has no name",
            Self::Regex => "the regular expression is not one of RE2's",
            Self::Range => "the end is before the start, or the steps have no length",
            Self::TimedOut => "the query took longer than it may",
            Self::SameLabels => "two series of the answer have the same labels",
            Self::ManyToMany => "several series on the one side have the labels that are matched",
            Self::MultipleMatches => {
                "several series match one, which group_left or group_right has to allow"
            }
            Self::Parameter => "the number of series to keep is not a whole one",
            Self::Extended => {
                "anchored and smoothed are for the functions that measure growth alone"
            }
        };
        f.write_str(sentence)
    }
}

/// Where in a query something is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Spot {
    /// In bytes from its start.
    at: usize,
    /// Counted from one.
    line: usize,
    /// In bytes of its line, counted from one.
    column: usize,
}

/// Why a query is refused, or not answered, and where in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    spot: Option<Spot>,
}

impl Error {
    /// The error of `kind` about the query as a whole.
    pub(crate) const fn whole(kind: Kind) -> Self {
        Self { kind, spot: None }
    }

    /// The error of `kind` at byte `at` of `query`.
    pub(crate) fn at_byte(kind: Kind, query: &str, at: usize) -> Self {
        let (line, column) = place(query, at);
        Self {
            kind,
            spot: Some(Spot { at, line, column }),
        }
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// The kind's name, as [`Kind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The byte of the query it is about, where it is about one place.
    #[must_use]
    pub fn at(&self) -> Option<usize> {
        self.spot.map(|spot| spot.at)
    }

    /// The line of that byte and its column, each counted from one, as
    /// Prometheus counts them.
    #[must_use]
    pub fn line_and_column(&self) -> Option<(usize, usize)> {
        self.spot.map(|spot| (spot.line, spot.column))
    }
}

/// The line byte `at` of `query` is on and its column there, in bytes, each
/// counted from one.
pub(crate) fn place(query: &str, at: usize) -> (usize, usize) {
    let before = query.as_bytes().get(..at).unwrap_or(query.as_bytes());
    let mut line = 0_usize;
    let mut column = 0_usize;
    for part in before.split(|byte| *byte == b'\n') {
        line = line.saturating_add(1);
        column = part.len().saturating_add(1);
    }
    (line, column)
}

/// The place, where there is one, and the kind's sentence: `1:5: no
/// function has this name`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(spot) = self.spot {
            write!(f, "{}:{}: ", spot.line, spot.column)?;
        }
        fmt::Display::fmt(&self.kind, f)
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind)
            .field("at", &self.spot.map(|spot| spot.at))
            .finish()
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
