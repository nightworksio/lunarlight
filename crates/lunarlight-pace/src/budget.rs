//! How many requests a run may send, and how much it may read.

use lunarlight_said::Sentence;

use crate::messages;

/// What a run may spend in all. Past either limit a request is refused and
/// not sent.
///
/// A run that goes wrong in a loop sends until something stops it. A
/// budget stops it at a number the caller chose, before a service that
/// counts calls, or bills for them, does.
///
/// ```
/// use lunarlight_pace::Budget;
///
/// let budget = Budget::UNLIMITED.requests(200).bytes(16 << 20);
/// assert_eq!(budget.requests, Some(200));
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Budget {
    /// How many requests may be let through. A request counts once it is
    /// let through, whether or not anything answers it: one that went out
    /// and timed out may still have been acted on.
    pub requests: Option<u64>,
    /// How many bytes of the answers' bodies may be read. They are counted
    /// as each answer comes, so the answer that crosses the line is kept
    /// whole, and the next request is refused.
    pub bytes: Option<u64>,
}

impl Budget {
    /// No limit on either, for a [`Pace`](crate::Pace) that only paces.
    pub const UNLIMITED: Self = Self {
        requests: None,
        bytes: None,
    };

    /// The same budget, with at most `most` requests.
    #[must_use]
    pub const fn requests(self, most: u64) -> Self {
        Self {
            requests: Some(most),
            ..self
        }
    }

    /// The same budget, with at most `most` bytes of answers read.
    #[must_use]
    pub const fn bytes(self, most: u64) -> Self {
        Self {
            bytes: Some(most),
            ..self
        }
    }

    /// The limit that is reached, by a run that has let `sent` requests
    /// through and read `read` bytes. The count of requests is told first,
    /// because it is the one a caller set out to keep.
    pub(crate) fn spent(self, sent: u64, read: u64) -> Option<BudgetError> {
        match (self.requests, self.bytes) {
            (Some(most), _) if sent >= most => Some(BudgetError::Requests(most)),
            (_, Some(most)) if read >= most => Some(BudgetError::Bytes(most)),
            _ => None,
        }
    }
}

/// Which limit of a [`Budget`] is reached, with the limit.
///
/// It says nothing of the request it refused, so it can be shown and
/// logged as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BudgetError {
    /// The run has let this many requests through.
    Requests(u64),
    /// The run has read at least this many bytes of answers.
    Bytes(u64),
}

impl BudgetError {
    /// The kind's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Requests(_) => "requests",
            Self::Bytes(_) => "bytes",
        }
    }
}

impl BudgetError {
    pub(crate) fn message(self) -> Sentence<'static> {
        match self {
            Self::Requests(most) => messages::budget_requests(most),
            Self::Bytes(most) => messages::budget_bytes(most),
        }
    }
}

lunarlight_said::says!(BudgetError);

impl std::error::Error for BudgetError {}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    #[test]
    fn a_budget_limits_what_it_is_given_and_nothing_else() {
        assert_eq!(Budget::default(), Budget::UNLIMITED);
        assert_eq!(
            Budget::UNLIMITED.requests(3),
            Budget {
                requests: Some(3),
                bytes: None
            }
        );
        assert_eq!(
            Budget::UNLIMITED.bytes(10),
            Budget {
                requests: None,
                bytes: Some(10)
            }
        );
        assert_eq!(
            Budget::UNLIMITED.bytes(10).requests(3),
            Budget {
                requests: Some(3),
                bytes: Some(10)
            }
        );
    }

    #[test]
    fn a_limit_is_spent_once_it_is_reached_and_not_before() {
        let budget = Budget::UNLIMITED.requests(3).bytes(10);
        assert_eq!(budget.spent(2, 9), None);
        assert_eq!(budget.spent(3, 0), Some(BudgetError::Requests(3)));
        assert_eq!(budget.spent(0, 10), Some(BudgetError::Bytes(10)));
        assert_eq!(budget.spent(4, 11), Some(BudgetError::Requests(3)));
        assert_eq!(Budget::UNLIMITED.spent(u64::MAX, u64::MAX), None);
        assert_eq!(
            Budget::UNLIMITED.requests(0).spent(0, 0),
            Some(BudgetError::Requests(0))
        );
        assert_eq!(Budget::UNLIMITED.bytes(10).spent(u64::MAX, 9), None);
        assert_eq!(
            Budget::UNLIMITED.bytes(10).spent(0, 11),
            Some(BudgetError::Bytes(10))
        );
    }

    #[test]
    fn a_spent_limit_names_itself_and_its_number_only() {
        for (spent, kind, shown) in [
            (
                BudgetError::Requests(1),
                "requests",
                "the budget of 1 request is spent",
            ),
            (
                BudgetError::Requests(200),
                "requests",
                "the budget of 200 requests is spent",
            ),
            (
                BudgetError::Bytes(1),
                "bytes",
                "the budget of 1 byte is spent",
            ),
            (
                BudgetError::Bytes(0),
                "bytes",
                "the budget of 0 bytes is spent",
            ),
        ] {
            assert_eq!(spent.kind(), kind);
            assert_eq!(spent.to_string(), shown);
            assert_eq!(spent.said().id(), format!("pace.budget.{kind}"));
        }
    }
}
