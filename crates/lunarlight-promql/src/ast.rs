//! What a query says, as a tree.

use crate::function::{Function, Type};
use crate::matcher::{Expression, Matcher};

/// An expression, where it starts, what it answers and how deep it is.
#[derive(Debug, Clone)]
pub(crate) struct Expr {
    /// The byte of the query it starts at.
    pub(crate) at: usize,
    /// How many expressions it nests, itself being one.
    pub(crate) depth: usize,
    /// What it answers.
    pub(crate) gives: Type,
    /// What it says.
    pub(crate) node: Node,
}

impl Expr {
    /// The expression within any parentheses around this one.
    pub(crate) fn bare(&self) -> &Self {
        let mut within = self;
        while let Node::Paren(inner) = &within.node {
            within = inner;
        }
        within
    }
}

/// What an expression says.
#[derive(Debug, Clone)]
pub(crate) enum Node {
    /// A number.
    Number(f64),
    /// A text.
    Text(String),
    /// A selector: the last sample of each series.
    Select(Select),
    /// A selector with a range: every sample within it.
    Range(Select, Length),
    /// An expression asked again at each step within a range.
    Subquery(Box<Subquery>),
    /// An expression between parentheses.
    Paren(Box<Expr>),
    /// An expression with a sign before it, `-` where it is so.
    Signed(bool, Box<Expr>),
    /// Two expressions with an operator between them.
    Binary(Box<Binary>),
    /// The series of an expression brought together.
    Aggregate(Box<Aggregate>),
    /// A function of its arguments.
    Call(Box<Call>),
}

/// A function of its arguments.
#[derive(Debug, Clone)]
pub(crate) struct Call {
    /// The function.
    pub(crate) function: &'static Function,
    /// Its arguments.
    pub(crate) arguments: Vec<Expr>,
    /// The regular expression among them, compiled, where it takes one.
    pub(crate) expression: Option<Expression>,
}

/// The moment `@` pins a selector or a subquery to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pin {
    /// A moment, in milliseconds since 1970.
    At(i64),
    /// The first moment of the query.
    Start,
    /// The last moment of the query.
    End,
}

/// How a selector reads the samples outside its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Extended {
    /// The last sample before the range stands at its start.
    Anchored,
    /// The value at each end of the range is drawn between the samples on
    /// either side of it.
    Smoothed,
}

/// Which moment is looked at.
#[derive(Debug, Clone, Default)]
pub(crate) struct Moment {
    /// How much earlier.
    pub(crate) offset: Option<Length>,
    /// What it is pinned to, whatever the step.
    pub(crate) pinned: Option<Pin>,
}

/// A selector.
#[derive(Debug, Clone)]
pub(crate) struct Select {
    /// Which of the query's selectors it is, counted from none.
    pub(crate) id: usize,
    /// What a series has to match.
    pub(crate) matchers: Vec<Matcher>,
    /// Which moment it looks at.
    pub(crate) moment: Moment,
    /// How it reads the samples outside its range.
    pub(crate) extended: Option<Extended>,
}

/// An expression asked again at each step within a range.
#[derive(Debug, Clone)]
pub(crate) struct Subquery {
    /// The expression.
    pub(crate) of: Expr,
    /// How long the range is.
    pub(crate) range: Length,
    /// How long a step is, or the engine's own where it does not say.
    pub(crate) step: Option<Length>,
    /// Which moment the range ends at.
    pub(crate) moment: Moment,
}

/// Two expressions with an operator between them.
#[derive(Debug, Clone)]
pub(crate) struct Binary {
    /// The operator.
    pub(crate) operator: Operator,
    /// What stands before it.
    pub(crate) left: Expr,
    /// What stands after it.
    pub(crate) right: Expr,
    /// Whether a comparison answers 1 or 0 and keeps every series.
    pub(crate) as_number: bool,
    /// Which series of the two are matched.
    pub(crate) matching: Matching,
}

/// Which series on the two sides of an operator are matched.
#[derive(Debug, Clone, Default)]
pub(crate) struct Matching {
    /// Whether the labels named are the only ones compared, rather than the
    /// ones that are not.
    pub(crate) on: bool,
    /// The labels named.
    pub(crate) labels: Vec<String>,
    /// Which side may have several series for one on the other.
    pub(crate) many: Many,
    /// The labels taken over from the side that has one.
    pub(crate) taken: Vec<String>,
}

/// Which side of an operator may have several series for one on the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Many {
    /// Neither.
    #[default]
    Neither,
    /// The left, `group_left`.
    Left,
    /// The right, `group_right`.
    Right,
}

/// An operator between two expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operator {
    /// One that works out a number from two.
    Arithmetic(Arithmetic),
    /// One that compares two numbers.
    Compare(Compare),
    /// One that keeps series by whether the other side has theirs.
    Set(Set),
    /// One that trims a native histogram, `</` or `>/`, and answers nothing
    /// for a number.
    Trim(&'static str),
}

/// What works out a number from two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arithmetic {
    /// `+`.
    Add,
    /// `-`.
    Subtract,
    /// `*`.
    Multiply,
    /// `/`.
    Divide,
    /// `%`.
    Remainder,
    /// `^`.
    Power,
    /// `atan2`.
    Atan2,
    /// `bitand`.
    And,
    /// `bitor`.
    Or,
    /// `bitxor`.
    Xor,
}

impl Arithmetic {
    /// Whether it divides, which nothing does by none in a length of time.
    pub(crate) const fn divides(self) -> bool {
        matches!(self, Self::Divide | Self::Remainder)
    }
}

/// What compares two numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Compare {
    /// `==`.
    Equal,
    /// `!=`.
    NotEqual,
    /// `<`.
    Less,
    /// `<=`.
    AtMost,
    /// `>`.
    More,
    /// `>=`.
    AtLeast,
}

/// What keeps series by whether the other side has theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Set {
    /// `and`: those the right side has too.
    And,
    /// `or`: those of the left, and those of the right it has not.
    Or,
    /// `unless`: those the right side has not.
    Unless,
}

/// The series of an expression brought together.
#[derive(Debug, Clone)]
pub(crate) struct Aggregate {
    /// What is worked out of each group.
    pub(crate) by: Aggregator,
    /// Whether the labels named are left out of a group's, rather than all
    /// it has.
    pub(crate) without: bool,
    /// The labels named.
    pub(crate) labels: Vec<String>,
    /// How many are kept, which quantile, or the label a value is held in.
    pub(crate) parameter: Option<Expr>,
    /// What is brought together.
    pub(crate) of: Expr,
}

/// What is worked out of a group of series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aggregator {
    /// The values added up.
    Sum,
    /// Their mean.
    Average,
    /// How many there are.
    Count,
    /// The smallest.
    Least,
    /// The largest.
    Most,
    /// 1, whatever they are.
    Group,
    /// Their standard deviation.
    Deviation,
    /// Their variance.
    Variance,
    /// The largest few.
    Top,
    /// The smallest few.
    Bottom,
    /// How many there are of each value.
    CountValues,
    /// A quantile of them.
    Quantile,
}

/// A length of time, which may be worked out from the query's own step and
/// range.
#[derive(Debug, Clone)]
pub(crate) enum Length {
    /// A number of seconds, written as one.
    Seconds(f64),
    /// The step of the query.
    Step,
    /// The time between the first and the last moment of the query.
    Range,
    /// The other way round.
    Negative(Box<Self>),
    /// One between parentheses, which is worked out when it is asked for.
    Paren(Box<Self>),
    /// The smaller of two, or the larger where it is so.
    Pick(bool, Box<Self>, Box<Self>),
    /// Two with an operator between them.
    Both(Arithmetic, Box<Self>, Box<Self>),
}
