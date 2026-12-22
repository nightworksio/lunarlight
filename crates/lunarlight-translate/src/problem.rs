//! A request that cannot be written, a service's answer that is no
//! translation, or a translation that lost the parts it keeps, explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, Lost};

/// What it means that the caller's own input was refused: nothing was
/// asked of the service.
const UNASKED: &str = "Nothing was asked of the service.";

/// What it means that the service was asked and nothing it answered is
/// used.
const UNUSED: &str = "Nothing the service answered was used.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::BadUrl | Kind::BadProject | Kind::BadRegion | Kind::BadLanguage => (
                "The service, or the language asked for, is not written as the service reads it.",
                UNASKED,
                "Name the API by its HTTPS URL, Google's project and location and Azure's region as each names them, and each language by a tag that names one.",
            ),
            // A key is refused as every component refuses a credential.
            Kind::BadKey => Credential::EXPLAINED,
            Kind::BadGlossary => (
                "The glossary is not one the service takes.",
                UNASKED,
                "Name a glossary by its id, and give one to create a name, at least one dictionary of each pair of languages once, and terms without control characters or spaces at their ends.",
            ),
            Kind::NoTexts => (
                "There is no text to translate.",
                UNASKED,
                "Give at least one text.",
            ),
            Kind::Unsupported => (
                "The service takes nothing of the kind asked for.",
                UNASKED,
                "Leave it out for this service, such as a formality it cannot hold to or a glossary it reads none of, or ask a service that takes it.",
            ),
            Kind::TooMany | Kind::TooLarge => (
                "The texts are more, or longer, than the service takes in one request.",
                UNUSED,
                "Split them into batches as the service's bounds allow, and a text that is too long on its own into parts.",
            ),
            Kind::Unauthorized => (
                "The service refused the key.",
                UNUSED,
                "Give a key or a token the service issued, with access to translation.",
            ),
            Kind::RateLimited | Kind::Overloaded => (
                "The service asks to be left alone for a while.",
                UNUSED,
                "Wait as long as it asked, then ask again.",
            ),
            Kind::Quota => (
                "The account has spent what it may.",
                UNUSED,
                "Raise the account's limit, add credit or turn its billing on; waiting does not help.",
            ),
            Kind::UnsupportedLanguage => (
                "The service does not translate between these languages.",
                UNUSED,
                "Ask another service, or translate through a language both are translated to and from.",
            ),
            Kind::NotFound => (
                "What the request names is not there.",
                UNUSED,
                "Name a glossary the service holds.",
            ),
            Kind::Rejected => (
                "The service refused the request as it is written.",
                UNUSED,
                "Read what the service said and change the request.",
            ),
            Kind::Unanswered(_) => (
                "The service did not answer.",
                "The request may or may not have reached it.",
                "Check that the service can be reached from here, then try again.",
            ),
            _ => (
                "The service's answer cannot be read.",
                UNUSED,
                "Try again later, and report the service if it answers the same.",
            ),
        };
        let problem = Problem::new(code, what, means, todo).with_detail(&self.to_string());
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
        Problem::new(
            code,
            "The service's translation does not hold the parts that are kept as they were sent.",
            "The translation of this text was not used; the others of its request were.",
            "Ask again, or send the text with fewer parts kept, and report the service if it answers the same.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use lunarlight_http::UnansweredKind;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        TRANSLATION = "ACME-9" { status: 502, title: "Translation", docs: "Look at the service." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        for (kind, what) in [
            (Kind::BadRegion, "The service, or the language"),
            (Kind::BadKey, "A credential could not be carried"),
            (Kind::BadGlossary, "The glossary is not"),
            (Kind::NoTexts, "There is no text"),
            (Kind::Unsupported, "The service takes nothing"),
            (Kind::TooMany, "The texts are more"),
            (Kind::Unauthorized, "The service refused the key"),
            (Kind::RateLimited, "The service asks to be left alone"),
            (Kind::Quota, "The account has spent"),
            (Kind::UnsupportedLanguage, "The service does not translate"),
            (Kind::NotFound, "What the request names"),
            (Kind::Rejected, "The service refused the request"),
            (
                Kind::Unanswered(UnansweredKind::TimedOut),
                "The service did not answer",
            ),
            (Kind::Malformed, "The service's answer cannot be read"),
        ] {
            let error = Error::answered(kind, 500);
            let problem = error.explain(TRANSLATION);
            assert_eq!(problem.code(), TRANSLATION);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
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
