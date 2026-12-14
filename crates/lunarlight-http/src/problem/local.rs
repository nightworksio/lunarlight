//! A request a local API's guard refused, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::local::{NotHere, NotHereKind};

/// A request that names somewhere other than where a local API listens may
/// be a page that rebound a name to it, and is not acted on; the client
/// that sent it is the one to name the API as it listens.
impl Explain for NotHere {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            NotHereKind::Origin => {
                "Send the request from a page served where the API listens, or with no Origin."
            }
            NotHereKind::Host => {
                "Address the API by a name it answers to, at the port it listens on."
            }
        };
        Problem::new(
            code,
            "The request names somewhere other than where this API listens.",
            "It is not acted on: a page that rebinds a name to this machine sends such a request.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Headers;
    use crate::local::Listening;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        ELSEWHERE = "ACME-5" { status: 403, title: "Elsewhere", docs: "See the detail." }
    }

    #[test]
    fn a_request_named_elsewhere_says_how_to_name_the_api() {
        let listening = Listening::here(8080);
        let refused = |headers: &[(&str, &str)]| {
            listening
                .admits(&Headers::received(headers.iter().copied()))
                .unwrap_err()
        };
        for (error, todo) in [
            (refused(&[("Host", "a.example:8080")]), "Address the API"),
            (
                refused(&[("Host", "localhost:8080"), ("Origin", "null")]),
                "Send the request from a page",
            ),
        ] {
            let explained = error.explain(ELSEWHERE);
            assert_eq!(explained.code(), ELSEWHERE);
            assert!(explained.what().starts_with("The request names somewhere"));
            assert!(explained.means().contains("rebinds"));
            assert!(explained.todo().starts_with(todo), "{}", explained.todo());
            assert_eq!(explained.detail(), Some(error.to_string().as_str()));
        }
    }
}
