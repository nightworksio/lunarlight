//! A signature that is not taken, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::TrustedRoot => (
                messages::explained_trusted_root_what(),
                messages::explained_unchecked(),
                messages::explained_trusted_root_todo(),
            ),
            Kind::Rule => (
                messages::explained_rule_what(),
                messages::explained_unchecked(),
                messages::explained_rule_todo(),
            ),
            Kind::Bundle | Kind::MediaType | Kind::Certificate => (
                messages::explained_unread_what(),
                messages::explained_untrusted(),
                messages::explained_unread_todo(),
            ),
            Kind::NoCertificate => (
                messages::explained_keyed_what(),
                messages::explained_untrusted(),
                messages::explained_keyed_todo(),
            ),
            Kind::Issuer | Kind::Subject | Kind::Claim | Kind::Identity => (
                messages::explained_signer_what(),
                messages::explained_untrusted(),
                messages::explained_signer_todo(),
            ),
            Kind::NoEntry | Kind::NoTime | Kind::NoProof => (
                messages::explained_unproved_what(),
                messages::explained_untrusted(),
                messages::explained_unproved_todo(),
            ),
            Kind::Log | Kind::Chain | Kind::Unlisted | Kind::Timestamp => (
                messages::explained_unvouched_what(),
                messages::explained_untrusted(),
                messages::explained_unvouched_todo(),
            ),
            Kind::Ahead => (
                messages::explained_ahead_what(),
                messages::explained_untrusted(),
                messages::explained_ahead_todo(),
            ),
            Kind::Content | Kind::PayloadType | Kind::Statement => (
                messages::explained_content_what(),
                messages::explained_untrusted(),
                messages::explained_content_todo(),
            ),
            Kind::Unverifiable => (
                messages::explained_unverifiable_what(),
                messages::explained_untrusted(),
                messages::explained_unverifiable_todo(),
            ),
            Kind::Version | Kind::EntryKind => (
                messages::explained_uncounted_what(),
                messages::explained_untrusted(),
                messages::explained_uncounted_todo(),
            ),
            _ => (
                messages::explained_other_what(),
                messages::explained_untrusted(),
                messages::explained_other_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        SIGNED = "ACME-9" { status: 502, title: "Signature", docs: "Look at the signature." }
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        for (kind, what) in [
            (Kind::TrustedRoot, "The trusted root cannot"),
            (Kind::Rule, "The rule the signer"),
            (Kind::MediaType, "The signature cannot be read"),
            (Kind::NoCertificate, "It was signed with a key"),
            (Kind::Subject, "It was signed by somebody else"),
            (Kind::NoProof, "The signature comes without"),
            (Kind::Unlisted, "The trusted root does not"),
            (Kind::Ahead, "It was signed later"),
            (Kind::Content, "Something else was signed"),
            (Kind::Unverifiable, "The signature could not"),
            (Kind::Version, "The signature is of a form"),
            (Kind::EntryKind, "The signature is of a form"),
            (Kind::Signature, "The signature is not of"),
        ] {
            let error = Error::from(kind);
            let problem = error.explain(SIGNED);
            assert_eq!(problem.code(), SIGNED);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(problem.said().is_some(), "{error}");
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }
}
