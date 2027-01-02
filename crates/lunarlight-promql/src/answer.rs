//! What a query is answered with.

use std::fmt;

use crate::labels::Labels;
use crate::samples::{Sample, Series};

/// The answer to a query.
///
/// Open to the fields an answer may gain, an exemplar or a flag that it is
/// partial, so a caller reads one and never builds or matches it whole.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Answer {
    /// What was asked for.
    pub value: Value,
    /// What makes the answer doubtful, as Prometheus words it: at most ten,
    /// and a count of the others.
    pub warnings: Vec<String>,
    /// What may be worth a look, worded and counted the same way.
    pub infos: Vec<String>,
    /// What it cost, for the limits to be set by.
    pub cost: Cost,
}

/// What a query cost, each part counted as the bound of
/// [`Limits`](crate::Limits) by its name counts it: a query is answered
/// within limits of exactly this, and refused within less.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct Cost {
    /// The samples read and worked out.
    pub samples: usize,
    /// The samples looked at in windows.
    pub reads: usize,
    /// The bytes of labels that expressions read. A store that hands the
    /// matchers on to a database counts none of its own.
    pub work: usize,
}

/// What a query asked for.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub enum Value {
    /// A number.
    Scalar(Sample),
    /// A text, and the moment it was asked at.
    Text(i64, String),
    /// A sample of each series, in the order the query put them in.
    Vector(Vec<(Labels, Sample)>),
    /// The samples of each series, in the order of their labels.
    Matrix(Vec<Series>),
}

/// What it is and how much of it there is, and not the text, which is the
/// query's own.
impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scalar(sample) => f.debug_tuple("Scalar").field(sample).finish(),
            Self::Text(at, _) => f.debug_tuple("Text").field(at).finish_non_exhaustive(),
            Self::Vector(vector) => f.debug_tuple("Vector").field(vector).finish(),
            Self::Matrix(matrix) => f.debug_tuple("Matrix").field(matrix).finish(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_shows_a_value_and_no_text() {
        let sample = Sample { at: 5, value: 1.5 };
        assert_eq!(
            format!("{:?}", Value::Scalar(sample)),
            "Scalar(Sample { at: 5, value: 1.5 })"
        );
        assert_eq!(
            format!("{:?}", Value::Text(5, "hunter2".to_owned())),
            "Text(5, ..)"
        );
        assert_eq!(
            format!("{:?}", Value::Vector(vec![(Labels::default(), sample)])),
            "Vector([(Labels { metric: \"\", names: [] }, Sample { at: 5, value: 1.5 })])"
        );
        let series = Series {
            labels: Labels::default(),
            samples: vec![sample],
        };
        assert!(format!("{:?}", Value::Matrix(vec![series])).starts_with("Matrix([Series {"));
    }
}
