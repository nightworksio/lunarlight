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

/// A token is whoever's presented it to renew; one that could not be
/// checked is explained as why its issuer did not say.
impl Explain for Refused {
    fn explain(&self, code: Code) -> Problem {
        let renew = "Ask the token's issuer for a new one, and send that.";
        let (what, todo) = match self {
            Self::Unchecked(error) => return error.explain(code),
            Self::Malformed => (
                "The request's access token is not written as one.",
                "Send the access token exactly as its issuer gave it.",
            ),
            Self::Type => (
                "The request's token does not say it is an access token.",
                "Send the access token, and not the ID token or the refresh token beside it.",
            ),
            Self::Algorithm => (
                "The access token is signed with an algorithm this API does not take.",
                "Have the issuer sign with one of the algorithms the API takes.",
            ),
            Self::Issuer => (
                "The access token is of no issuer this API takes tokens of.",
                "Ask one of the authorization servers the API's metadata names.",
            ),
            Self::Bound => (
                "The access token is bound to a key, and this API takes bearer tokens alone.",
                "Ask the issuer for a token that is bound to no key.",
            ),
            Self::Audience => (
                "The access token is meant for another API.",
                "Ask the issuer for a token whose audience is this API.",
            ),
            Self::Expired => ("The access token has expired.", renew),
            Self::NotYet => (
                "The access token is not valid yet.",
                "Check the clocks of the issuer and of this machine.",
            ),
            Self::UnknownKey => (
                "The access token names a key its issuer does not publish.",
                renew,
            ),
            Self::UnfitKey => (
                "The key the access token names does not fit how it is signed.",
                "Check which algorithm the issuer signs with and that its keys are for it.",
            ),
            Self::Signature => ("The access token's signature is not its issuer's.", renew),
            Self::Inactive => ("The access token's issuer says it is not active.", renew),
            Self::Scope => (
                "The access token lacks a scope this request needs.",
                "Ask the issuer for a token with the scope the challenge names.",
            ),
        };
        Problem::new(code, what, "The request was not carried out.", todo)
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

    #[test]
    fn each_refusal_of_a_token_says_what_to_do() {
        let said: Vec<(String, String)> = [
            Refused::Malformed,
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
            Refused::Scope,
        ]
        .iter()
        .map(|refused| {
            let problem = refused.explain(OAUTH);
            assert_eq!(problem.code(), OAUTH);
            assert_eq!(problem.means(), "The request was not carried out.");
            assert!(!problem.todo().is_empty(), "{refused:?}");
            (problem.what().to_owned(), problem.todo().to_owned())
        })
        .collect();
        for (at, (what, _)) in said.iter().enumerate() {
            assert!(!what.is_empty(), "{at}");
            assert!(
                said.iter().skip(at + 1).all(|(other, _)| other != what),
                "{what}"
            );
        }
    }

    #[test]
    fn a_token_that_was_not_checked_is_explained_as_why() {
        let busy = Error::from(Reason::Busy);
        assert_eq!(
            Refused::from(busy.clone()).explain(OAUTH).what(),
            busy.explain(OAUTH).what()
        );
    }
}
