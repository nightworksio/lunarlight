//! A token refused, or not made, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a presented token is refused: whoever holds it is
/// not let in, and nothing it asks for is done.
const REFUSED: &str = "Whoever presented it is not let in, and nothing it opens was done.";

/// What to do about a refused token: it is no fault of the application.
const ASK_AGAIN: &str =
    "Ask for a new link or token, and use it once, as it was sent and before it expires.";

/// What it means that the caller's own input was refused.
const UNMADE: &str = "No token was made or read.";

/// Every refusal of a presented token is one sentence to whoever presented it:
/// an answer that tells an expired token from a forged one tells whoever stole
/// one that it was good. Which it was is the detail, which is for the log and in
/// no answer.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            kind if kind.refused() => ("The token is not accepted.", REFUSED, ASK_AGAIN),
            Kind::BadKeyId | Kind::WeakKey | Kind::WrongKey => (
                "A key is not one tokens are signed or read with.",
                UNMADE,
                "Name each key by 1 to 64 letters, digits, `-` and `_`, once, and give a shared key of 32 random bytes or more, or an Ed25519 key.",
            ),
            Kind::BadPurpose
            | Kind::BadLasts
            | Kind::BadSubject
            | Kind::BadIssuer
            | Kind::BadAudience => (
                "What a token was asked to carry is outside what a token carries.",
                UNMADE,
                "Name the purpose by 1 to 64 letters, digits, `-` and `_`, and not as a standard type of JWT such as `at`, let it last from a second to 400 days, and keep a subject, an issuer and an audience from 1 to 128 bytes.",
            ),
            Kind::BadTime => (
                "The clock reads a time no token is written at.",
                UNMADE,
                "Check the host's clock.",
            ),
            Kind::BadHash => (
                "A kept hash of a token is not written as one.",
                UNMADE,
                "Keep it as `sha256:` and the 64 lowercase hex digits of the token's SHA-256.",
            ),
            Kind::BadDigits | Kind::BadCode | Kind::BadKept => (
                "A one-time code is not written as one.",
                UNMADE,
                "Give codes 6 to 10 digits, and TOTP codes 6 to 8, and keep a code as `hmac-sha256:` and the 64 lowercase hex digits its keeping wrote.",
            ),
            Kind::BadSecret => (
                "A TOTP secret is not written as one.",
                UNMADE,
                "Give the secret as the base32 an authenticator app shows, of 16 to 64 bytes; draw a new one as 20 random bytes.",
            ),
            Kind::BadStep => (
                "A TOTP step is not one a code is worked out at.",
                UNMADE,
                "Give a step as a whole number from 0 to 2^53 - 1: the step a check answered, kept as it was answered.",
            ),
            Kind::BadLabel => (
                "An authenticator app cannot list a code under the name it was given.",
                UNMADE,
                "Name the application and the account by 1 to 128 bytes each, with no `:` in either.",
            ),
            Kind::Crypto => (
                "The key could not sign or check a token here.",
                UNMADE,
                "Give a signer and a verifier that take HMAC-SHA-256 and Ed25519, and a key they take.",
            ),
            _ => (
                "No random bytes could be drawn.",
                UNMADE,
                "Check that the host has a source of random bytes; no token is made from a weaker one.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        TOKEN = "ACME-4" { status: 403, title: "Token", docs: "Ask for a new link." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        for (kind, what) in [
            (Kind::Malformed, "The token is not accepted."),
            (Kind::UnknownKey, "The token is not accepted."),
            (Kind::WrongAlgorithm, "The token is not accepted."),
            (Kind::BadSignature, "The token is not accepted."),
            (Kind::WrongPurpose, "The token is not accepted."),
            (Kind::WrongIssuer, "The token is not accepted."),
            (Kind::WrongAudience, "The token is not accepted."),
            (Kind::NotYetValid, "The token is not accepted."),
            (Kind::Expired, "The token is not accepted."),
            (Kind::AlreadyUsed, "The token is not accepted."),
            (Kind::BadKeyId, "A key is not"),
            (Kind::WeakKey, "A key is not"),
            (Kind::WrongKey, "A key is not"),
            (Kind::BadPurpose, "What a token was asked"),
            (Kind::BadLasts, "What a token was asked"),
            (Kind::BadSubject, "What a token was asked"),
            (Kind::BadIssuer, "What a token was asked"),
            (Kind::BadAudience, "What a token was asked"),
            (Kind::BadTime, "The clock reads"),
            (Kind::BadHash, "A kept hash"),
            (Kind::BadDigits, "A one-time code"),
            (Kind::BadCode, "A one-time code"),
            (Kind::BadKept, "A one-time code"),
            (Kind::BadSecret, "A TOTP secret"),
            (Kind::BadStep, "A TOTP step"),
            (Kind::BadLabel, "An authenticator app cannot"),
            (Kind::Crypto, "The key could not"),
            (Kind::Unrandom, "No random bytes"),
        ] {
            let error = Error::new(kind);
            let problem = error.explain(TOKEN);
            assert_eq!(problem.code(), TOKEN);
            assert!(problem.what().starts_with(what), "{kind:?}");
            let means = if kind.refused() { REFUSED } else { UNMADE };
            assert_eq!(problem.means(), means, "{kind:?}");
            assert_eq!(problem.todo() == ASK_AGAIN, kind.refused(), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
