//! A webhook sender's errors, explained.
//!
//! Each error's own sentence is its problem's detail, which is kept for
//! the log and left out of the document a client is answered with.

use lunarlight_problem::{Code, Explain, Problem};

use crate::messages;
use crate::policy::PolicyError;
use crate::webhooks::{RunError, Unsignable};

/// A client no webhook is sent through.
impl Explain for PolicyError {
    fn explain(&self, code: Code) -> Problem {
        let mended = match self {
            Self::Inward => messages::explained_unheld_inward(),
            Self::Unchecked => messages::explained_unheld_unchecked(),
            Self::Following => messages::explained_unheld_following(),
            Self::Untimed => messages::explained_unheld_untimed(),
        };
        Problem::saying(
            code,
            &messages::explained_unheld_what(),
            &messages::explained_unheld_means(),
            &mended,
        )
        .detailed(self)
    }
}

/// An event no webhook can carry.
impl Explain for Unsignable {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_unsignable_what(),
            &messages::explained_unsignable_means(),
            &messages::explained_unsignable_todo(),
        )
        .detailed(self)
    }
}

/// A run that ended before it was done.
impl Explain for RunError {
    fn explain(&self, code: Code) -> Problem {
        let failed = match self {
            Self::Store(_) => messages::explained_run_store(),
            Self::Subscribers(_) => messages::explained_run_subscribers(),
        };
        Problem::saying(
            code,
            &failed,
            &messages::explained_run_means(),
            &messages::explained_run_todo(),
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_pace::WorkError;
    use lunarlight_said::{Said, Says as _};
    use lunarlight_store::StoreError;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FAILED = "ACME-1" { status: 500, title: "Failed", docs: "See the detail." }
    }

    #[test]
    fn each_error_says_what_it_is_and_how_it_is_mended() {
        let unheld = [
            PolicyError::Inward,
            PolicyError::Unchecked,
            PolicyError::Following,
            PolicyError::Untimed,
        ];
        let mut mended: Vec<String> = Vec::new();
        for one in unheld {
            let problem = one.explain(FAILED);
            assert_eq!(problem.detail(), Some(one.to_string().as_str()));
            assert!(problem.said().is_some(), "{one}");
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(one.said().json())
            );
            mended.push(problem.todo().to_owned());
        }
        mended.dedup();
        assert_eq!(mended.len(), unheld.len());
        let unsignable = Unsignable.explain(FAILED);
        assert_eq!(unsignable.detail(), Some(Unsignable.to_string().as_str()));
        assert_eq!(
            unsignable.detail_said().map(Said::id),
            Some("webhook_sender.unsignable")
        );
        let store = RunError::from(StoreError::unavailable("down"));
        let subscribers = RunError::from(WorkError::again("down"));
        assert_eq!((store.kind(), subscribers.kind()), ("store", "subscribers"));
        assert_ne!(store.to_string(), subscribers.to_string());
        // What the application says of a subscriber may name them.
        assert_eq!(
            subscribers.said().json(),
            r#"{"id":"webhook_sender.run.subscribers","arguments":{"reason":{"id":"pace.work.failed","arguments":{"reason":null}}}}"#
        );
        for error in [&store, &subscribers] {
            let problem = error.explain(FAILED);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(error.said().json())
            );
        }
        assert_ne!(
            store.explain(FAILED).what(),
            subscribers.explain(FAILED).what()
        );
    }
}
