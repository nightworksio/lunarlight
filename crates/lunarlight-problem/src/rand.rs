//! Random bytes that could not be drawn, explained.
//!
//! Here and not beside the error, because `lunarlight-rand` is in the base
//! layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_rand::RandomError;

use crate::code::Code;
use crate::problem::{Explain, Problem};

/// The host's own account is the detail, for whoever runs it: it names the
/// failure and never a byte that was drawn.
impl Explain for RandomError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "This host gave no random bytes.",
            "Nothing that has to be impossible to guess, such as a token, a key or a nonce, can be made.",
            "Check that this host has a source of random bytes, then try again.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        NO_RANDOM = "ACME-1" { status: 500, title: "No random bytes", docs: "Try again." }
    }

    #[test]
    fn a_host_without_random_bytes_says_what_cannot_be_made_and_keeps_its_account() {
        let error = RandomError::Unavailable {
            detail: "getrandom: this target is not supported".to_owned(),
        };
        let problem = error.explain(NO_RANDOM);
        assert_eq!(problem.code(), NO_RANDOM);
        assert_eq!(problem.what(), "This host gave no random bytes.");
        assert_eq!(
            problem.means(),
            "Nothing that has to be impossible to guess, such as a token, a key or a nonce, can be made."
        );
        assert_eq!(
            problem.todo(),
            "Check that this host has a source of random bytes, then try again."
        );
        assert_eq!(
            problem.detail(),
            Some("the host gave no random bytes: getrandom: this target is not supported")
        );
    }
}
