//! An expression that is not RE2's, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// The words are Go's, which are what a person looks up, and quote the
/// part of the expression they are about: the one who wrote it reads them.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::of(code, SAID, self)
    }
}

/// What it is, what it means and what to do, whatever is wrong with it.
const SAID: [&str; 3] = [
    "The regular expression cannot be read.",
    "It is not in the syntax of RE2, so nothing was matched by it.",
    "Mend the part of the expression the detail names.",
];

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_RE2 = "ACME-1" { status: 422, title: "No expression", docs: "Mend the expression." }
    }

    #[test]
    fn a_refusal_says_what_go_says() {
        let problem = crate::rust("a**").unwrap_err().explain(NO_RE2);
        assert_eq!(problem.code(), NO_RE2);
        assert_eq!([problem.what(), problem.means(), problem.todo()], SAID);
        assert_eq!(
            problem.detail(),
            Some("invalid nested repetition operator: `**`")
        );
    }
}
