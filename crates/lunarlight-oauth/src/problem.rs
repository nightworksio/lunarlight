//! A token that could not be had, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Reason};

/// A setting is the caller's to correct; an answer is the service's, and
/// says whether asking again may help.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Reason::Setting => (
                "A value for the OAuth request cannot be sent as it is.",
                "Nothing was sent, so no token was asked for.",
                "Correct the client id, secret, scope or other value: none may be empty or named twice.",
            ),
            Reason::Url => (
                "The OAuth URL is not one a credential may be sent to.",
                "Nothing was sent, so no credential left the application.",
                "Use an https URL without a login or a fragment; http is taken for this machine alone unless it is allowed.",
            ),
            Reason::Refused => (
                "The OAuth service refused the request.",
                "No token was given.",
                "Check the client's credentials, the grant and the scope against the service's error code.",
            ),
            Reason::Busy => (
                "The OAuth service asked to be asked again later.",
                "No token was given this time.",
                "Ask again after the time it named.",
            ),
            Reason::TooLarge => (
                "The OAuth service answered with more than is read.",
                "The answer was not read, so no token was taken from it.",
                "Check that the URL is the service's token or metadata endpoint.",
            ),
            Reason::Malformed => (
                "The OAuth answer is not written as its specification writes it.",
                "Nothing was taken from it.",
                "Check that the URL is the service's token or metadata endpoint.",
            ),
            Reason::Tokenless => (
                "The OAuth service answered without a token that can be sent.",
                "No token was given.",
                "Check that the grant asks for an access token.",
            ),
            Reason::Issuer => (
                "The OAuth answer names another issuer than the one asked.",
                "Nothing was taken from it, as it may come from another service.",
                "Set the issuer exactly as the service names itself.",
            ),
            Reason::State => (
                "The browser came back with another state than it was sent with.",
                "The answer was refused, as it may not be one this application asked for.",
                "Sign in again from the start.",
            ),
            Reason::Unsigned => (
                "The OAuth assertion could not be signed.",
                "Nothing was sent.",
                "Check that the key is one the algorithm signs with.",
            ),
            Reason::Unrandom => (
                "No random bytes could be drawn for the OAuth request.",
                "Nothing was sent.",
                "Check the host's source of random bytes.",
            ),
            Reason::Unanswered => (
                "Nothing answered the request for the provider's keys.",
                "No token of the provider's can be checked until its keys are read.",
                "Check that the jwks_uri of the provider's metadata can be reached from here.",
            ),
            Reason::UnknownKey => (
                "The token names a key its provider does not publish.",
                "The token was not checked, and nothing it says was taken.",
                "Sign in again; if it goes on, check that the token is the provider's.",
            ),
            Reason::UnfitKey => (
                "The provider publishes no key that fits how the token is signed.",
                "The token was not checked, and nothing it says was taken.",
                "Check which algorithm the provider signs with and that its keys are for it.",
            ),
        };
        Problem::new(code, what, means, todo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        OAUTH = "ACME-4" { status: 502, title: "No token", docs: "Correct the setting." }
    }

    #[test]
    fn each_reason_is_explained_under_the_callers_code() {
        for reason in [
            Reason::Setting,
            Reason::Url,
            Reason::Refused,
            Reason::Busy,
            Reason::TooLarge,
            Reason::Malformed,
            Reason::Tokenless,
            Reason::Issuer,
            Reason::State,
            Reason::Unsigned,
            Reason::Unrandom,
            Reason::Unanswered,
            Reason::UnknownKey,
            Reason::UnfitKey,
        ] {
            let problem = Error::from(reason).explain(OAUTH);
            assert_eq!(problem.code(), OAUTH);
            assert!(!problem.what().is_empty(), "{reason:?}");
            assert!(!problem.means().is_empty(), "{reason:?}");
            assert!(!problem.todo().is_empty(), "{reason:?}");
        }
        assert_eq!(
            Error::from(Reason::State).explain(OAUTH).todo(),
            "Sign in again from the start."
        );
    }
}
