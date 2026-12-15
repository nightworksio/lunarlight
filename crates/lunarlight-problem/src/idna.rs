//! A domain name IDNA refuses, explained.
//!
//! Here and not beside the error, because `lunarlight-idna` is in the base
//! layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_idna::Error;

use crate::code::Code;
use crate::problem::{Explain, Problem};

/// The error is the kind of fault and holds nothing of the name, so its own
/// sentence is the detail, and what to do follows from the kind.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Punycode => {
                "Write the label in its own script, or as the `xn--` its registry gave it."
            }
            Self::Length | Self::TooLong => {
                "Write each label in 1 to 63 bytes once it is in ASCII, and the name in at most 253."
            }
            _ => {
                "Write the name as it is registered, in letters, digits and hyphens of one script a label."
            }
        };
        Problem::new(
            code,
            "A domain name could not be read.",
            "Nothing is sent to it or matched by it.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        NO_NAME = "ACME-1" { status: 422, title: "No name", docs: "Write it again." }
    }

    #[test]
    fn each_name_refused_says_why_and_what_to_do() {
        let written = "Write the name as it is registered, in letters, digits and hyphens of one script a label.";
        let lengths =
            "Write each label in 1 to 63 bytes once it is in ASCII, and the name in at most 253.";
        for (error, todo) in [
            (
                Error::Punycode,
                "Write the label in its own script, or as the `xn--` its registry gave it.",
            ),
            (Error::Length, lengths),
            (Error::TooLong, lengths),
            (Error::Disallowed, written),
            (Error::Hyphen, written),
            (Error::Mark, written),
            (Error::Normalization, written),
            (Error::Joiner, written),
            (Error::Bidi, written),
            (Error::Std3, written),
        ] {
            let problem = error.explain(NO_NAME);
            assert_eq!(problem.code(), NO_NAME);
            assert_eq!(problem.what(), "A domain name could not be read.");
            assert_eq!(problem.means(), "Nothing is sent to it or matched by it.");
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
