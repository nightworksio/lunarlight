//! A token refused, or not made, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

/// Every refusal of a presented token is one sentence to whoever presented it:
/// an answer that tells an expired token from a forged one tells whoever stole
/// one that it was good. Which it was is the detail, which is for the log and in
/// no answer.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let unmade = messages::explained_unmade();
        let (what, means, todo) = match self.reason() {
            kind if kind.refused() => (
                messages::explained_refused_what(),
                messages::explained_refused_means(),
                messages::explained_refused_todo(),
            ),
            Kind::BadKeyId | Kind::WeakKey | Kind::WrongKey => (
                messages::explained_key_what(),
                unmade,
                messages::explained_key_todo(),
            ),
            Kind::BadPurpose
            | Kind::BadLasts
            | Kind::BadSubject
            | Kind::BadIssuer
            | Kind::BadAudience => (
                messages::explained_carried_what(),
                unmade,
                messages::explained_carried_todo(),
            ),
            Kind::BadTime => (
                messages::explained_time_what(),
                unmade,
                messages::explained_time_todo(),
            ),
            Kind::BadHash => (
                messages::explained_hash_what(),
                unmade,
                messages::explained_hash_todo(),
            ),
            Kind::BadDigits | Kind::BadCode | Kind::BadKept => (
                messages::explained_code_what(),
                unmade,
                messages::explained_code_todo(),
            ),
            Kind::BadSecret => (
                messages::explained_secret_what(),
                unmade,
                messages::explained_secret_todo(),
            ),
            Kind::BadStep => (
                messages::explained_step_what(),
                unmade,
                messages::explained_step_todo(),
            ),
            Kind::BadLabel => (
                messages::explained_label_what(),
                unmade,
                messages::explained_label_todo(),
            ),
            Kind::Crypto => (
                messages::explained_crypto_what(),
                unmade,
                messages::explained_crypto_todo(),
            ),
            _ => (
                lunarlight_said::explained::unrandom(),
                unmade,
                messages::explained_unrandom_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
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
            let means = if kind.refused() {
                "Whoever presented it is not let in, and nothing it opens was done."
            } else {
                "No token was made or read."
            };
            assert_eq!(problem.means(), means, "{kind:?}");
            let again = "Ask for a new link or token, and use it once, as it was sent and before it expires.";
            assert_eq!(problem.todo() == again, kind.refused(), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            // What to do is of the same group as what happened.
            let said = problem.said().unwrap();
            // Missing random bytes are said as every crate says them; what
            // to do about them is the token's own.
            let group = match said.what().id().strip_suffix(".what") {
                Some(group) => group.to_owned(),
                None => format!("token.explained.{}", kind.name()),
            };
            assert_eq!(said.todo().id(), format!("{group}.todo"), "{kind:?}");
        }
    }
}
