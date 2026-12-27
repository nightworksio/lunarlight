//! A token that could not be had, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Reason, Refused};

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
            Reason::Resource => (
                "The metadata names another API than the one it was asked for.",
                "Nothing was taken from it, as it may describe another service.",
                "Name the API exactly as its metadata names it, a trailing slash included.",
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
                "Nothing answered the request for the provider's keys or after a token.",
                "No token of the provider's can be checked until it answers.",
                "Check that the jwks_uri and the introspection_endpoint of its metadata can be reached from here.",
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

/// Every refusal of a token is one sentence to whoever presented it, as its
/// challenge says one [fault](Refused::fault) for each: an answer that tells a
/// wrong audience from a wrong signature helps whoever forges one. Which it was
/// is the detail, which is for the log and in no answer.
///
/// A scope that is missing is told, since the token is good, and so is that a
/// token could not be checked, without the words of its issuer.
impl Explain for Refused {
    fn explain(&self, code: Code) -> Problem {
        let undone = "The request was not carried out.";
        let said = match self {
            Self::Unchecked(_) => [
                "The access token could not be checked.",
                "The request was not carried out, and the token may be good.",
                "Send the request again later.",
            ],
            Self::Scope => [
                "The access token lacks a scope this request needs.",
                undone,
                "Ask the issuer for a token with the scope the challenge names.",
            ],
            _ => [
                "The access token is not accepted.",
                undone,
                "Ask one of the authorization servers the API's metadata names for another one, for this API, and send it as it is given.",
            ],
        };
        Problem::of(code, said, self)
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
            Reason::Resource,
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

    /// The three sentences `refused` is answered with, its detail being its own.
    fn said(refused: &Refused) -> [String; 3] {
        let problem = refused.explain(OAUTH);
        assert_eq!(problem.code(), OAUTH);
        assert_eq!(problem.detail(), Some(refused.to_string().as_str()));
        [problem.what(), problem.means(), problem.todo()].map(str::to_owned)
    }

    #[test]
    fn each_refusal_of_a_token_is_one_sentence_and_its_reason_the_detail() {
        let one = said(&Refused::Malformed);
        assert_eq!(one[0], "The access token is not accepted.");
        for refused in [
            Refused::Type,
            Refused::Algorithm,
            Refused::Issuer,
            Refused::Bound,
            Refused::Audience,
            Refused::Expired,
            Refused::NotYet,
            Refused::UnknownKey,
            Refused::UnfitKey,
            Refused::Signature,
            Refused::Inactive,
        ] {
            assert_eq!(said(&refused), one, "{refused:?}");
        }
        let scope = said(&Refused::Scope);
        assert_eq!(
            scope[0],
            "The access token lacks a scope this request needs."
        );
        assert_eq!(scope[1], one[1]);
    }

    #[test]
    fn a_token_that_was_not_checked_may_be_good_and_its_issuer_s_words_are_the_detail() {
        let unchecked = Refused::from(Error::from(Reason::Busy));
        let [what, means, todo] = said(&unchecked);
        assert_eq!(what, "The access token could not be checked.");
        assert!(means.ends_with("the token may be good."));
        assert_eq!(todo, "Send the request again later.");
    }
}
