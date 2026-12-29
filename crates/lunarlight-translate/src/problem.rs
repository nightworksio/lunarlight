//! A request that cannot be written, a service's answer that is no
//! translation, or a translation that lost the parts it keeps, explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, Lost, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        // Nothing was asked of the service where the caller's own input was
        // refused, and nothing it answered is used where it was asked.
        let unasked = messages::explained_unasked();
        let unused = messages::explained_unused();
        let (what, means, todo) = match self.reason() {
            Kind::BadUrl | Kind::BadProject | Kind::BadRegion | Kind::BadLanguage => (
                messages::explained_written_what(),
                unasked,
                messages::explained_written_todo(),
            ),
            // A key is refused as every component refuses a credential.
            Kind::BadKey => Credential::explained(),
            Kind::BadGlossary => (
                messages::explained_glossary_what(),
                unasked,
                messages::explained_glossary_todo(),
            ),
            Kind::NoTexts => (
                messages::explained_no_texts_what(),
                unasked,
                messages::explained_no_texts_todo(),
            ),
            Kind::Unsupported => (
                messages::explained_unsupported_what(),
                unasked,
                messages::explained_unsupported_todo(),
            ),
            Kind::TooMany | Kind::TooLarge => (
                messages::explained_too_much_what(),
                unused,
                messages::explained_too_much_todo(),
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
            Kind::UnsupportedLanguage => (
                messages::explained_language_what(),
                unused,
                messages::explained_language_todo(),
            ),
            Kind::NotFound => (
                messages::explained_not_found_what(),
                unused,
                messages::explained_not_found_todo(),
            ),
            Kind::Rejected => (
                messages::explained_rejected_what(),
                unused,
                messages::explained_rejected_todo(),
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

/// A translation that could not be read back with the parts it keeps:
/// that text's alone, since the others of its request are read all the
/// same.
impl Explain for Lost {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_lost_what(),
            &messages::explained_lost_means(),
            &messages::explained_lost_todo(),
        )
        .detailed(self)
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
        TRANSLATION = "ACME-9" { status: 502, title: "Translation", docs: "Look at the service." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let (unasked, unused) = (
            "Nothing was asked of the service.",
            "Nothing the service answered was used.",
        );
        let credential = Credential::EXPLAINED.1;
        let unanswered = "The request may or may not have reached it.";
        for (kind, what, means) in [
            (Kind::BadRegion, "The service, or the language", unasked),
            (
                Kind::BadKey,
                "A credential could not be carried",
                credential,
            ),
            (Kind::BadGlossary, "The glossary is not", unasked),
            (Kind::NoTexts, "There is no text", unasked),
            (Kind::Unsupported, "The service takes nothing", unasked),
            (Kind::TooMany, "The texts are more", unused),
            (Kind::Unauthorized, "The service refused the key", unused),
            (
                Kind::RateLimited,
                "The service asks to be left alone",
                unused,
            ),
            (Kind::Quota, "The account has spent", unused),
            (
                Kind::UnsupportedLanguage,
                "The service does not translate",
                unused,
            ),
            (Kind::NotFound, "What the request names", unused),
            (Kind::Rejected, "The service refused the request", unused),
            (
                Kind::Unanswered(UnansweredKind::TimedOut),
                "The service did not answer",
                unanswered,
            ),
            (
                Kind::Malformed,
                "The service's answer cannot be read",
                unused,
            ),
        ] {
            let error = Error::answered(kind, 500);
            let problem = error.explain(TRANSLATION);
            assert_eq!(problem.code(), TRANSLATION);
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
    fn a_lost_translation_says_which_way_it_was_lost() {
        for lost in Lost::ALL {
            let problem = lost.explain(TRANSLATION);
            assert_eq!(problem.code(), TRANSLATION);
            assert!(problem.what().starts_with("The service's translation"));
            assert!(problem.means().contains("this text"));
            assert!(problem.todo().starts_with("Ask again"));
            assert_eq!(problem.detail(), Some(lost.to_string().as_str()));
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(lost.said().json())
            );
            assert_eq!(problem.retry_after(), None);
        }
    }

    #[test]
    fn a_wait_the_service_asked_for_is_the_problem_s_retry() {
        let error = Error::answered(Kind::RateLimited, 429).waiting(Some(Duration::from_secs(9)));
        assert_eq!(
            error.explain(TRANSLATION).retry_after(),
            Some(Duration::from_secs(9))
        );
    }
}
