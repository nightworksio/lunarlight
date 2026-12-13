//! The bound a caller sets on how long an answer is waited for.

use std::fmt;
use std::time::Duration;

/// How long any answer of the database is waited for, where the caller sets
/// it rather than the timeouts: more than no time.
///
/// A bound of none would give a connection up before the database could
/// say anything, every transaction failing as one the database went silent
/// on, so it is refused where it is made rather than met as a closed
/// connection on every use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnswerBound(Duration);

impl AnswerBound {
    /// A bound of `bound`.
    ///
    /// # Errors
    ///
    /// [`NoAnswer`] where `bound` is zero.
    pub const fn new(bound: Duration) -> Result<Self, NoAnswer> {
        if bound.is_zero() {
            Err(NoAnswer)
        } else {
            Ok(Self(bound))
        }
    }

    /// How long it is.
    #[must_use]
    pub const fn get(self) -> Duration {
        self.0
    }
}

/// Why an answer bound cannot be made: it is zero, and no answer comes in
/// no time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoAnswer;

impl NoAnswer {
    /// The word for this refusal, `no_answer`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_answer"
    }
}

impl fmt::Display for NoAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an answer is waited for more than no time")
    }
}

impl std::error::Error for NoAnswer {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bound_of_no_time_is_refused() {
        assert_eq!(AnswerBound::new(Duration::ZERO), Err(NoAnswer));
        let least = Duration::from_nanos(1);
        assert_eq!(AnswerBound::new(least).map(AnswerBound::get), Ok(least));
        assert_eq!(
            AnswerBound::new(Duration::MAX).map(AnswerBound::get),
            Ok(Duration::MAX)
        );
    }

    #[test]
    fn no_answer_says_what_a_bound_is() {
        assert_eq!(NoAnswer.kind(), "no_answer");
        assert_eq!(
            NoAnswer.to_string(),
            "an answer is waited for more than no time"
        );
    }
}
