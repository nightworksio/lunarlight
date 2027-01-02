//! A spent budget, an overdrawn allowance, a tripped breaker and work that
//! was not done, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::allowance::Overdrawn;
use crate::breaking::BreakingError;
use crate::budget::BudgetError;
use crate::failure::WorkError;
use crate::kept::KeptError;
use crate::messages;

/// The same sentence as the error, with what to do about it. A spent budget
/// is a limit the caller set, so what to do is to look at the run before
/// raising it.
impl Explain for BudgetError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Requests(_) => messages::explained_budget_requests_todo(),
            Self::Bytes(_) => messages::explained_budget_bytes_todo(),
        };
        Problem::saying(
            code,
            &messages::explained_budget_what(&self.message()),
            &messages::explained_budget_means(),
            &todo,
        )
    }
}

/// The work was refused before it started, so nothing was spent on it. The
/// allowance is a limit the caller set, so what to do is to look at the run
/// before raising it.
impl Explain for Overdrawn {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_allowance_what(&self.message()),
            &messages::explained_allowance_means(),
            &messages::explained_allowance_todo(),
        )
    }
}

/// A breaker refused the request before it was sent, so nothing was changed
/// there. An open one is waited out; one whose store failed is the store's
/// to mend, and until it is, no request goes through it.
impl Explain for BreakingError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Open { .. } => (
                messages::explained_open_what(),
                messages::explained_open_todo(),
            ),
            Self::Trying { .. } => (
                messages::explained_trying_what(),
                messages::explained_trying_todo(),
            ),
            Self::Unkept(_) => (
                messages::explained_unkept_what(),
                messages::explained_unkept_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_breaker_means(), &todo).detailed(self)
    }
}

/// The store a breaker is kept in did not answer, so whether the service may
/// be asked is not known; the store's own words are withheld as they were
/// made.
impl Explain for KeptError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_store_what(),
            &messages::explained_store_means(),
            &messages::explained_store_todo(),
        )
        .detailed(self)
    }
}

/// A piece of work that failed, by whether trying again may do it; its
/// reason is the detail.
impl Explain for WorkError {
    fn explain(&self, code: Code) -> Problem {
        let means = if self.passes() {
            messages::explained_work_again()
        } else {
            messages::explained_work_never()
        };
        Problem::saying(
            code,
            &messages::explained_work_what(),
            &means,
            &messages::explained_work_todo(),
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::{Said, Says as _};

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        SPENT = "ACME-2" { status: 429, title: "Budget spent", docs: "Raise the budget." }
    }

    #[test]
    fn a_tripped_breaker_says_why_and_what_to_do() {
        let until = jiff::Timestamp::UNIX_EPOCH;
        for (tripped, what, todo) in [
            (
                BreakingError::Open { until },
                "The request was not sent: the service failed too often, and is not asked for a while.",
                "Wait until the pause is over; a request then is let through to try the service.",
            ),
            (
                BreakingError::Trying { until },
                "The request was not sent: another request is trying whether the service is back.",
                "Wait for that request's answer, and ask again.",
            ),
            (
                BreakingError::Unkept(crate::KeptError::new("gone")),
                "The request was not sent: the breaker's state could not be read or written.",
                "Check the store the breaker is kept in: until it answers, no request goes through it.",
            ),
        ] {
            let problem = tripped.explain(SPENT);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "Nothing was sent, so nothing was changed there."
            );
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(tripped.to_string().as_str()));
            assert!(problem.said().is_some(), "{tripped}");
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(tripped.said().json())
            );
        }
    }

    #[test]
    fn an_unkept_breaker_says_the_store_did_not_answer() {
        let unkept = KeptError::new("the store is gone");
        let problem = unkept.explain(SPENT);
        assert_eq!(
            problem.what(),
            "The store the breaker is kept in did not answer."
        );
        assert_eq!(
            problem.means(),
            "Whether the service may be asked is not known, so no request goes through the breaker."
        );
        assert_eq!(problem.todo(), "Check the store the breaker is kept in.");
        assert_eq!(problem.detail(), Some("the store is gone"));
    }

    #[test]
    fn an_overdrawn_allowance_says_what_was_asked_and_what_to_do() {
        let allowance = crate::Allowance::new(crate::Currency::TOKENS, 1_000);
        let overdrawn = allowance.spend(1_001).unwrap_err();
        let problem = overdrawn.explain(SPENT);
        assert_eq!(problem.code(), SPENT);
        assert_eq!(
            problem.what(),
            "The work was not started: the allowance of 1000 tokens cannot pay for 1001 more tokens: 1000 are left."
        );
        assert_eq!(
            problem.means(),
            "Nothing was spent on it, and what the run spent before stays spent."
        );
        assert_eq!(
            problem.todo(),
            "Find out what spent so much, and raise the allowance if the run needs it."
        );
    }

    #[test]
    fn a_spent_budget_says_which_and_what_to_do() {
        for (spent, what, todo) in [
            (
                BudgetError::Requests(200),
                "The request was not sent: the budget of 200 requests is spent.",
                "Find out what asked for so many, and raise the budget if the run needs them.",
            ),
            (
                BudgetError::Bytes(1),
                "The request was not sent: the budget of 1 byte is spent.",
                "Find out what read so much, and raise the budget if the run needs it.",
            ),
        ] {
            let problem = spent.explain(SPENT);
            assert_eq!(problem.code(), SPENT);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "Nothing was sent, so nothing was changed there, and no request of this run will be."
            );
            assert_eq!(problem.todo(), todo);
            let said = problem.said().unwrap().what().json();
            assert!(said.contains(&spent.said().json()), "{said}");
        }
    }

    #[test]
    fn work_that_failed_says_whether_it_is_tried_again_with_its_reason_as_the_detail() {
        let again = WorkError::again("the service is down").explain(SPENT);
        assert_eq!(again.what(), "A piece of work was not done.");
        let means = again.means();
        assert!(means.starts_with("It is tried again"), "{means}");
        assert_eq!(again.detail(), Some("the service is down"));
        let never = WorkError::never("the account is gone").explain(SPENT);
        let means = never.means();
        assert!(means.starts_with("It is given up at once"), "{means}");
        assert_eq!(never.detail(), Some("the account is gone"));
    }
}
