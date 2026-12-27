//! A signature that is not taken, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that what was signed is not taken.
const UNTRUSTED: &str = "What was signed is not to be trusted.";

/// What it means that nothing was checked.
const UNCHECKED: &str = "Nothing was checked.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::TrustedRoot => (
                "The trusted root cannot be read.",
                UNCHECKED,
                "Fetch it again with a TUF client, such as `cosign trusted-root create`.",
            ),
            Kind::Rule => (
                "The rule the signer is held to holds nobody to anything, or is too long.",
                UNCHECKED,
                "Write the issuer or the identity out, with a `*` for one part of it at most.",
            ),
            Kind::Bundle | Kind::MediaType | Kind::Certificate => (
                "The signature cannot be read.",
                UNTRUSTED,
                "Fetch it again, and have it made again in the bundle format, version 0.3, where it still cannot be read.",
            ),
            Kind::NoCertificate => (
                "It was signed with a key and not by an identity.",
                UNTRUSTED,
                "Check it against that key, or have it signed keylessly.",
            ),
            Kind::Issuer | Kind::Subject | Kind::Claim | Kind::Identity => (
                "It was signed by somebody else than expected.",
                UNTRUSTED,
                "Find out who published it. Change the identity expected only where its owner says it changed.",
            ),
            Kind::NoEntry | Kind::NoTime | Kind::NoProof => (
                "The signature comes without the proof of when it was made, or that it is public.",
                UNTRUSTED,
                "Have it signed again with a log and a timestamp, or say that a private instance keeps none.",
            ),
            Kind::Log | Kind::Chain | Kind::Unlisted | Kind::Timestamp => (
                "The trusted root does not vouch for the signature.",
                UNTRUSTED,
                "Renew the trusted root, and see that it is of the instance that signed.",
            ),
            Kind::Ahead => (
                "It was signed later than it is checked.",
                UNTRUSTED,
                "Set the clock of the machine that checks it.",
            ),
            Kind::Content | Kind::PayloadType | Kind::Statement => (
                "Something else was signed than what was asked about.",
                UNTRUSTED,
                "Ask for the signature of the file, or for the attestation, whichever it is.",
            ),
            Kind::Unverifiable => (
                "The signature could not be checked.",
                UNTRUSTED,
                "Check it with an implementation that takes the key's algorithm.",
            ),
            _ => (
                "The signature is not of what it comes with.",
                UNTRUSTED,
                "Fetch both again from where they were published, and do not use them where that changes nothing.",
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
            (Kind::Signature, "The signature is not of"),
        ] {
            let error = Error::from(kind);
            let problem = error.explain(SIGNED);
            assert_eq!(problem.code(), SIGNED);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
