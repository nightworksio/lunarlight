//! A request that cannot be written, or a model's answer that is no
//! answer, explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that the caller's own input was refused: nothing was
/// asked of the provider.
const UNASKED: &str = "Nothing was asked of the provider.";

/// What it means that the provider was asked and nothing it answered is
/// used.
const UNUSED: &str = "Nothing the model answered was used.";

/// What it means that the model answered and was paid for, and the answer
/// was not used.
const PAID: &str = "The provider counts the tokens of the answer all the same.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::BadUrl
            | Kind::BadModel
            | Kind::BadName
            | Kind::BadMessages
            | Kind::BadSetting => (
                "The provider, the model or what was asked of it is not written as every provider reads it.",
                UNASKED,
                "Name the API by its HTTPS URL and the model by its id, start and end the messages with the user's, taking turns, and keep the most tokens above none and the temperature from 0 to 2.",
            ),
            // A key is refused as every component refuses a credential.
            Kind::BadKey => Credential::EXPLAINED,
            Kind::BadSchema => (
                "The schema is outside the subset every provider holds an answer to.",
                UNASKED,
                "Make every object list each property as required and set `additionalProperties` to `false`, use `anyOf` and `[\"type\", \"null\"]` for a choice, and move bounds and formats into a `description`.",
            ),
            Kind::BadQuestions => (
                "The questions are not what the provider takes.",
                UNASKED,
                "Ask at least one question, give each choice 1 to 255 options and each score 1 to 10 levels, nest the state no deeper than 64, and write each image's reference where the image belongs.",
            ),
            Kind::Unsupported => (
                "The provider takes nothing of the kind asked for.",
                UNASKED,
                "Leave it out for this provider, such as the temperature for Anthropic, or ask it the way it is asked.",
            ),
            Kind::Unauthorized => (
                "The provider refused the key.",
                UNUSED,
                "Give a key the provider issued for this API, with access to the model.",
            ),
            Kind::RateLimited | Kind::Overloaded => (
                "The provider asks to be left alone for a while.",
                UNUSED,
                "Wait as long as it asked, then ask again.",
            ),
            Kind::Quota => (
                "The account has spent what it may.",
                UNUSED,
                "Raise the account's limit or add credit; waiting does not help.",
            ),
            Kind::ContextTooLong => (
                "The prompt is longer than the model takes.",
                UNUSED,
                "Send less, or ask a model with a longer context.",
            ),
            Kind::Rejected => (
                "The provider refused the request as it is written.",
                UNUSED,
                "Read what the provider said, such as a model it does not know, and change the request.",
            ),
            Kind::Refused => (
                "The model declined to answer.",
                PAID,
                "Change what is asked; asking the same again is likely declined again.",
            ),
            Kind::CutOff => (
                "The answer was cut off at its most tokens.",
                PAID,
                "Ask again with more tokens, or for a shorter answer.",
            ),
            Kind::NotJson | Kind::OffSchema => (
                "The model wrote an answer that does not meet the schema.",
                PAID,
                "Ask again, or ask a provider that holds the answer to the schema strictly.",
            ),
            Kind::TooCostly => (
                "The model wrote an answer that takes longer to check against the schema than is taken.",
                PAID,
                "Give the check more steps, or give the schema fewer unions to try each value against.",
            ),
            Kind::Unanswered(_) => (
                "The provider did not answer.",
                "The request may or may not have reached it.",
                "Check that the provider can be reached from here, then try again.",
            ),
            _ => (
                "The provider's answer cannot be read.",
                UNUSED,
                "Try again later, and report the provider if it answers the same.",
            ),
        };
        let problem = Problem::new(code, what, means, todo).with_detail(&self.to_string());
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

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        MODEL = "ACME-9" { status: 502, title: "Model", docs: "Look at the model." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        for (kind, what) in [
            (Kind::BadModel, "The provider, the model"),
            (Kind::BadKey, "A credential could not be carried"),
            (Kind::BadSchema, "The schema is outside"),
            (Kind::BadQuestions, "The questions are not"),
            (Kind::Unsupported, "The provider takes nothing"),
            (Kind::Unauthorized, "The provider refused the key"),
            (Kind::RateLimited, "The provider asks to be left alone"),
            (Kind::Quota, "The account has spent"),
            (Kind::ContextTooLong, "The prompt is longer"),
            (Kind::Rejected, "The provider refused the request"),
            (Kind::Refused, "The model declined"),
            (Kind::CutOff, "The answer was cut off"),
            (Kind::OffSchema, "The model wrote an answer"),
            (
                Kind::TooCostly,
                "The model wrote an answer that takes longer",
            ),
            (
                Kind::Unanswered(UnansweredKind::TimedOut),
                "The provider did not answer",
            ),
            (Kind::Malformed, "The provider's answer cannot be read"),
        ] {
            let error = Error::answered(kind, 500);
            let problem = error.explain(MODEL);
            assert_eq!(problem.code(), MODEL);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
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
