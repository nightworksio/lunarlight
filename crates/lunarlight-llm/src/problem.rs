//! A request that cannot be written, or a model's answer that is no
//! answer, explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        // Nothing was asked of the provider where the caller's own input was
        // refused, nothing it answered is used where it was asked, and an
        // answer the model gave is paid for though it is not used.
        let unasked = messages::explained_unasked();
        let unused = messages::explained_unused();
        let paid = messages::explained_paid();
        let (what, means, todo) = match self.reason() {
            Kind::BadUrl
            | Kind::BadModel
            | Kind::BadName
            | Kind::BadMessages
            | Kind::BadSetting => (
                messages::explained_written_what(),
                unasked,
                messages::explained_written_todo(),
            ),
            // A key is refused as every component refuses a credential.
            Kind::BadKey => Credential::explained(),
            Kind::BadSchema => (
                messages::explained_schema_what(),
                unasked,
                messages::explained_schema_todo(),
            ),
            Kind::BadQuestions => (
                messages::explained_questions_what(),
                unasked,
                messages::explained_questions_todo(),
            ),
            Kind::Unsupported => (
                messages::explained_unsupported_what(),
                unasked,
                messages::explained_unsupported_todo(),
            ),
            Kind::Unauthorized => (
                messages::explained_unauthorized_what(),
                unused,
                messages::explained_unauthorized_todo(),
            ),
            Kind::RateLimited | Kind::Overloaded => (
                messages::explained_wait_what(),
                unused,
                messages::explained_wait_todo(),
            ),
            Kind::Quota => (
                messages::explained_quota_what(),
                unused,
                messages::explained_quota_todo(),
            ),
            Kind::ContextTooLong => (
                messages::explained_context_what(),
                unused,
                messages::explained_context_todo(),
            ),
            Kind::Rejected => (
                messages::explained_rejected_what(),
                unused,
                messages::explained_rejected_todo(),
            ),
            Kind::Refused => (
                messages::explained_refused_what(),
                paid,
                messages::explained_refused_todo(),
            ),
            Kind::CutOff => (
                messages::explained_cut_off_what(),
                paid,
                messages::explained_cut_off_todo(),
            ),
            Kind::NotJson | Kind::OffSchema => (
                messages::explained_off_schema_what(),
                paid,
                messages::explained_off_schema_todo(),
            ),
            Kind::TooCostly => (
                messages::explained_too_costly_what(),
                paid,
                messages::explained_too_costly_todo(),
            ),
            Kind::Unanswered(_) => (
                messages::explained_unanswered_what(),
                messages::explained_unanswered_means(),
                messages::explained_unanswered_todo(),
            ),
            _ => (
                messages::explained_unread_what(),
                unused,
                messages::explained_unread_todo(),
            ),
        };
        let problem = Problem::saying(code, &what, &means, &todo).detailed(self);
        match self.retry_after() {
            Some(wait) => problem.with_retry_after(wait),
            None => problem,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use lunarlight_http::UnansweredKind;
    use lunarlight_said::{Said, Says};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        MODEL = "ACME-9" { status: 502, title: "Model", docs: "Look at the model." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let unasked = "Nothing was asked of the provider.";
        let unused = "Nothing the model answered was used.";
        let paid = "The provider counts the tokens of the answer all the same.";
        let credential = Credential::EXPLAINED.1;
        let unanswered = "The request may or may not have reached it.";
        for (kind, what, means) in [
            (Kind::BadModel, "The provider, the model", unasked),
            (
                Kind::BadKey,
                "A credential could not be carried",
                credential,
            ),
            (Kind::BadSchema, "The schema is outside", unasked),
            (Kind::BadQuestions, "The questions are not", unasked),
            (Kind::Unsupported, "The provider takes nothing", unasked),
            (Kind::Unauthorized, "The provider refused the key", unused),
            (
                Kind::RateLimited,
                "The provider asks to be left alone",
                unused,
            ),
            (Kind::Quota, "The account has spent", unused),
            (Kind::ContextTooLong, "The prompt is longer", unused),
            (Kind::Rejected, "The provider refused the request", unused),
            (Kind::Refused, "The model declined", paid),
            (Kind::CutOff, "The answer was cut off", paid),
            (Kind::OffSchema, "The model wrote an answer", paid),
            (
                Kind::TooCostly,
                "The model wrote an answer that takes longer",
                paid,
            ),
            (
                Kind::Unanswered(UnansweredKind::TimedOut),
                "The provider did not answer",
                unanswered,
            ),
            (
                Kind::Malformed,
                "The provider's answer cannot be read",
                unused,
            ),
        ] {
            let error = Error::answered(kind, 500);
            let problem = error.explain(MODEL);
            assert_eq!(problem.code(), MODEL);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.means(), means, "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(Says::said(&error).json())
            );
            assert!(problem.said().is_some(), "{kind:?}");
            assert_eq!(problem.retry_after(), None);
        }
    }

    #[test]
    fn a_wait_the_provider_asked_for_is_the_problem_s_retry() {
        let error = Error::answered(Kind::Overloaded, 529).waiting(Some(Duration::from_secs(9)));
        assert_eq!(
            error.explain(MODEL).retry_after(),
            Some(Duration::from_secs(9))
        );
    }
}
