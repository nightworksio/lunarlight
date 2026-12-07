//! A document, a delivery or an answer that was refused, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that a delivery was refused.
const UNDELIVERED: &str = "The activity was not taken, and nothing in it was read.";

/// What it means that a document was refused.
const UNREAD: &str = "Nothing the document says was used.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::Signature
            | Kind::Misdirected
            | Kind::Algorithm
            | Kind::Digest(_)
            | Kind::Forged
            | Kind::Impersonated => (
                "The delivery is not signed as its sender's.",
                UNDELIVERED,
                "Ask the sending server to sign its deliveries over their target, host, date and digest with the key its actor publishes, and to keep its clock set by NTP.",
            ),
            Kind::BadResource | Kind::BadId => (
                "An address is not one that is read.",
                "Nothing was asked of any server.",
                "Write an account as `user@host` and an id as an HTTPS URL that names a host.",
            ),
            Kind::Status | Kind::NotActivityJson => (
                "The server did not answer with the document.",
                UNREAD,
                "Check that the address names a document the server serves, then try again.",
            ),
            _ => (
                "The document cannot be read as ActivityPub.",
                UNREAD,
                "Report it to whoever runs the server that wrote it.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_signature::cavage::Refused;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FEDERATION = "ACME-9" { status: 403, title: "Federation", docs: "Look at the delivery." }
    }

    #[test]
    fn each_refusal_explains_itself_under_the_caller_s_code() {
        for (error, starts) in [
            (Error::from(Refused::Stale), "The delivery"),
            (Error::from(Kind::BadId), "An address"),
            (Error::answered(404), "The server"),
            (Error::from(Kind::Repeated), "The document"),
        ] {
            let problem = error.explain(FEDERATION);
            assert!(problem.what().starts_with(starts), "{}", problem.what());
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
