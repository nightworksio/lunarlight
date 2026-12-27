//! A webhook sender's errors, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for
//! the log and left out of the document a client is answered with.

use lunarlight_problem::{Code, Explain, Problem};

use crate::policy::Unheld;
use crate::webhooks::{RunError, Unsignable};

/// A client no webhook is sent through.
impl Explain for Unheld {
    fn explain(&self, code: Code) -> Problem {
        let mended = match self {
            Self::Inward => "Send webhooks under a policy that lets a request lead out alone.",
            Self::Unchecked => {
                "Hold the client to `Policy::STANDARD`, which checks where each name leads."
            }
            Self::Following => "Send webhooks under a policy that follows no redirect.",
            Self::Untimed => "Send webhooks under a policy that gives an answer a total time.",
        };
        let said = [
            "The webhooks have no client they may be sent through.",
            "The application does not run as it was written.",
            mended,
        ];
        Problem::of(code, said, self)
    }
}

/// An event no webhook can carry.
impl Explain for Unsignable {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "An event cannot be sent as a webhook.",
            "Nothing of it was written.",
            "Give the event an id without a full stop.",
        ];
        Problem::of(code, said, self)
    }
}

/// A run that ended before it was done.
impl Explain for RunError {
    fn explain(&self, code: Code) -> Problem {
        let failed = match self {
            Self::Store(_) => "The webhooks' tables could not be used.",
            Self::Subscribers(_) => "The webhooks' subscribers could not be told of.",
        };
        let said = [
            failed,
            "What was not written down is sent again, under its id.",
            "Mend what the detail says; the next run goes on from there.",
        ];
        Problem::of(code, said, self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_pace::Failure;
    use lunarlight_store::StoreError;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FAILED = "ACME-1" { status: 500, title: "Failed", docs: "See the detail." }
    }

    #[test]
    fn each_error_says_what_it_is_and_how_it_is_mended() {
        let unheld = [
            Unheld::Inward,
            Unheld::Unchecked,
            Unheld::Following,
            Unheld::Untimed,
        ];
        let mut mended: Vec<String> = Vec::new();
        for one in unheld {
            let problem = one.explain(FAILED);
            assert_eq!(problem.detail(), Some(one.to_string().as_str()));
            mended.push(problem.todo().to_owned());
        }
        mended.dedup();
        assert_eq!(mended.len(), unheld.len());
        let unsignable = Unsignable.explain(FAILED);
        assert_eq!(unsignable.detail(), Some(Unsignable.to_string().as_str()));
        let store = RunError::from(StoreError::unavailable("down"));
        let subscribers = RunError::from(Failure::again("down"));
        assert_eq!((store.kind(), subscribers.kind()), ("store", "subscribers"));
        assert_ne!(store.to_string(), subscribers.to_string());
        for error in [&store, &subscribers] {
            let problem = error.explain(FAILED);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
        assert_ne!(
            store.explain(FAILED).what(),
            subscribers.explain(FAILED).what()
        );
    }
}
