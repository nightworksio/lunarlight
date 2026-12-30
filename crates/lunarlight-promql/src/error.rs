//! Why a query is refused, or not answered.

use std::fmt;

use lunarlight_lines::{Ends, Lines, Position, Unit};
use lunarlight_said::Message;

use crate::messages;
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

impl Kind {
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLong { most } => messages::kind_too_long(most),
            Self::TooDeep { most } => messages::kind_too_deep(most),
            Self::Syntax => messages::kind_syntax(),
            Self::Number => messages::kind_number(),
            Self::Duration => messages::kind_duration(),
            Self::Text => messages::kind_text(),
            Self::UnknownFunction => messages::kind_unknown_function(),
            Self::Experimental { name } => messages::kind_experimental(name),
            Self::Type => messages::kind_type(),
            Self::Arguments => messages::kind_argument_count(),
            Self::Selector => messages::kind_selector(),
            Self::Modifier => messages::kind_modifier(),
            Self::Matching => messages::kind_matching(),
            Self::Label => messages::kind_label(),
            Self::Regex => messages::kind_regex(),
            Self::RegexTooLarge { most } => messages::kind_regex_too_large(most),
            Self::TooManyRegexes { most } => messages::kind_too_many_regexes(most),
            Self::Range => messages::kind_range(),
            Self::TooManySteps { most } => messages::kind_too_many_steps(most),
            Self::TooManySeries { most } => messages::kind_too_many_series(most),
            Self::TooManySamples { most } => messages::kind_too_many_samples(most),
            Self::TooManyReads { most } => messages::kind_too_many_reads(most),
            Self::TooMuchWork { most } => messages::kind_too_much_work(most),
            Self::TimedOut => messages::kind_timed_out(),
            Self::SameLabels => messages::kind_same_labels(),
            Self::ManyToMany => messages::kind_many_to_many(),
            Self::MultipleMatches => messages::kind_multiple_matches(),
            Self::Parameter => messages::kind_parameter(),
            Self::Extended => messages::kind_extended(),
            Self::Samples(error) => error.message(),
        }
    }
}

lunarlight_said::says!(Kind);

/// Where in a query something is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Spot {
    /// In bytes from its start.
    at: usize,
    /// Its line and its column, as [`position`] counts them.
    position: Position,
}

/// Why a query is refused, or not answered, and where in it.
///
/// Where is a byte, and a line and a column, `1:5`, and not a
/// `lunarlight_lines::Place` alone: Prometheus' API words an error and a
/// note so, and the answers of the API are its text (ADR-0008 names this
/// reader as the exception). An error about the query as a whole, as a
/// limit passed while it is answered, is about no place in it.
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
        Self {
            kind,
            spot: Some(Spot {
                at,
                position: position(query, at),
            }),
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
        self.spot
            .map(|spot| (spot.position.line, spot.position.column))
    }
}

/// The line byte `at` of `query` is on and its column there, each counted
/// from one, as Prometheus counts them: a line is ended by `\n` alone, and
/// a column counts bytes. A byte past the end is where the query ends.
pub(crate) fn position(query: &str, at: usize) -> Position {
    // An offset no further than the query's end always has a position in
    // bytes, so the first column stands for an answer that never comes.
    Lines::with_ends(query, Ends::Newline)
        .position(at.min(query.len()), Unit::Byte)
        .unwrap_or(Position::new(1, 1))
}

/// The place, where there is one, and the kind's sentence: `1:5: no
/// function has this name`.
impl Error {
    fn message(&self) -> Message<'_> {
        match self.spot {
            Some(spot) => messages::at(spot.position.line, spot.position.column, &self.kind),
            None => self.kind.message(),
        }
    }
}

lunarlight_said::says!(Error);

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
