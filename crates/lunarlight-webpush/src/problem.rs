//! A push that could not be written, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self.reason() {
            Kind::Endpoint => (
                messages::explained_endpoint_what(),
                messages::explained_endpoint_todo(),
            ),
            Kind::Service => (
                messages::explained_service_what(),
                messages::explained_service_todo(),
            ),
            Kind::Subscription => (
                messages::explained_subscription_what(),
                messages::explained_subscription_todo(),
            ),
            Kind::Keys => (
                messages::explained_keys_what(),
                messages::explained_keys_todo(),
            ),
            Kind::Topic => (
                messages::explained_topic_what(),
                messages::explained_topic_todo(),
            ),
            Kind::Ttl => (
                messages::explained_ttl_what(),
                messages::explained_ttl_todo(),
            ),
            Kind::TooLong => (
                messages::explained_too_long_what(),
                messages::explained_too_long_todo(),
            ),
            Kind::Lifetime => (
                messages::explained_lifetime_what(),
                messages::explained_lifetime_todo(),
            ),
            Kind::Sealing => (
                messages::explained_sealing_what(),
                messages::explained_sealing_todo(),
            ),
            Kind::Signing => (
                messages::explained_signing_what(),
                messages::explained_signing_todo(),
            ),
        };
        Problem::saying(code, &what, &messages::explained_unsent(), &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_crypto::CryptoError;
    use lunarlight_said::Says as _;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNPUSHED = "ACME-1" { status: 422, title: "Not pushed", docs: "Push again." }
    }

    #[test]
    fn each_refusal_says_what_happened_and_what_to_do() {
        let cases = [
            (Error::new(Kind::Endpoint), "subscribe again"),
            (Error::new(Kind::Service), "Apple's push service"),
            (Error::new(Kind::Subscription), "toJSON()"),
            (Error::new(Kind::Keys), "p256dh and auth"),
            (Error::new(Kind::Topic), "1 to 32"),
            (Error::new(Kind::Ttl), "2147483648"),
            (Error::new(Kind::TooLong), "less padding"),
            (Error::new(Kind::Lifetime), "24 hours"),
            (
                Error::refused(Kind::Sealing, CryptoError::Refused { name: None }),
                "random bytes",
            ),
            (
                Error::refused(Kind::Signing, CryptoError::Refused { name: None }),
                "public half",
            ),
        ];
        for (error, todo) in cases {
            let problem = error.explain(UNPUSHED);
            assert_eq!(problem.code(), UNPUSHED);
            assert_eq!(problem.means(), "Nothing was sent to the push service.");
            assert_ne!(problem.what(), "");
            assert!(problem.todo().contains(todo), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }
}
