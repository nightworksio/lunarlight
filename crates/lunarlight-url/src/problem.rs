//! A text that is no URL, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// The error is the kind of fault and holds nothing of the text, so its own
/// sentence is the detail, and what to do follows from the kind.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::NoBase => "Write the URL whole, its scheme first, as `https://example.com/`.",
            Self::Port => "Write the port as a whole number from 0 to 65535, or leave it out.",
            Self::Ipv6 => {
                "Write the IPv6 address in brackets as eight groups of hex digits, a run of zeros as `::`."
            }
            _ => "Write the host as a domain name or an IP address.",
        };
        Problem::new(
            code,
            "A URL could not be read.",
            "Nothing is sent to it.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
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
        ] {
            let problem = error.explain(NO_URL);
            assert_eq!(problem.code(), NO_URL);
            assert_eq!(problem.what(), "A URL could not be read.");
            assert_eq!(problem.means(), "Nothing is sent to it.");
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
