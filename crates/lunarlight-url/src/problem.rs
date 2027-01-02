//! A text that is no URL, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, messages};

/// The error is the kind of fault and holds nothing of the text, so its own
/// sentence is the detail, and what to do follows from the kind.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::NoBase => messages::explained_todo_no_base(),
            Self::Port => messages::explained_todo_port(),
            Self::Ipv6 => messages::explained_todo_ipv6(),
            Self::TooLong => messages::explained_todo_too_long(),
            _ => messages::explained_todo_host(),
        };
        Problem::saying(
            code,
            &messages::explained_what(),
            &messages::explained_means(),
            &todo,
        )
        .detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_URL = "ACME-1" { status: 422, title: "No URL", docs: "Write it again." }
    }

    #[test]
    fn each_text_refused_says_why_and_what_to_do() {
        let host = "Write the host as a domain name or an IP address.";
        for (error, todo) in [
            (
                Error::NoBase,
                "Write the URL whole, its scheme first, as `https://example.com/`.",
            ),
            (
                Error::Port,
                "Write the port as a whole number from 0 to 65535, or leave it out.",
            ),
            (
                Error::Ipv6,
                "Write the IPv6 address in brackets as eight groups of hex digits, a run of zeros as `::`.",
            ),
            (Error::HostMissing, host),
            (Error::EmptyHost, host),
            (Error::ForbiddenCodePoint, host),
            (Error::Ipv4, host),
            (Error::Domain(lunarlight_idna::Error::Bidi), host),
            (
                Error::TooLong,
                "Shorten the URL: a long text belongs in the body of a request, not in its URL.",
            ),
        ] {
            let problem = error.explain(NO_URL);
            assert_eq!(problem.code(), NO_URL);
            assert_eq!(problem.what(), "A URL could not be read.");
            assert_eq!(problem.means(), "Nothing is sent to it.");
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(error.said().id(), format!("url.kind.{}", error.kind()));
        }
        assert_eq!(
            Error::Domain(lunarlight_idna::Error::Bidi).said().json(),
            r#"{"id":"url.kind.domain","arguments":{"fault":{"id":"idna.name.bidi","arguments":{}}}}"#
        );
    }
}
