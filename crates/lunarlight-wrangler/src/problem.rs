//! A Wrangler file that was not read, explained as a problem.

use lunarlight_problem::{Code, Explain, Problem};

use crate::WranglerError;

/// A file that was not read is refused whole, as a deployment read from
/// part of one names crons or bindings Wrangler does not deploy. The
/// detail is the error's own sentence, which never quotes the file.
impl Explain for WranglerError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Toml(_) | Self::Json(_) => {
                "Check that the file is one Wrangler reads, as `wrangler deploy --dry-run` does."
            }
            Self::Shape(_) => {
                "Write the key as Wrangler takes it, as its configuration docs name it."
            }
            Self::Unnamed => "Name the file wrangler.toml, wrangler.json or wrangler.jsonc.",
        };
        Problem::new(
            code,
            "The Worker's Wrangler file cannot be read.",
            "Nothing of what it deploys was read.",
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
        UNREAD = "ACME-1" { status: 422, title: "Unread", docs: "Fix the Wrangler file." }
    }

    #[test]
    fn each_error_says_what_it_means_and_what_to_do() {
        let toml = crate::Wrangler::read("wrangler.toml", "name = ").unwrap_err();
        let json = crate::Wrangler::read("wrangler.json", "{").unwrap_err();
        let cases = [
            (toml, "Check that the file is one Wrangler reads"),
            (json, "Check that the file is one Wrangler reads"),
            (
                WranglerError::Shape("triggers.crons.0".to_owned()),
                "Write the key as Wrangler takes it",
            ),
            (WranglerError::Unnamed, "Name the file wrangler.toml"),
        ];
        for (error, todo) in cases {
            let problem = error.explain(UNREAD);
            assert_eq!(problem.code(), UNREAD);
            assert_eq!(problem.what(), "The Worker's Wrangler file cannot be read.");
            assert_eq!(problem.means(), "Nothing of what it deploys was read.");
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert!(!problem.detail().unwrap_or_default().contains("triggers"));
        }
    }
}
