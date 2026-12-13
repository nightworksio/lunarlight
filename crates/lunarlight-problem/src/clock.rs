//! A timeout that could not be made, explained.
//!
//! Here and not beside the error, because `lunarlight-clock` is in the
//! base layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_clock::NoTimeout;

use crate::code::Code;
use crate::problem::{Explain, Problem};

/// A timeout is the program's own choice, so the fault is its to change;
/// no timeout was made, so nothing was begun that would wait on it. The
/// error's own sentence is the detail, and names the ceiling where the
/// timeout was held to one.
impl Explain for NoTimeout {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A timeout could not be made for the time given.",
            "Nothing was begun that would wait on it, so nothing was changed.",
            TODO,
        )
        .with_detail(&self.to_string())
    }
}

/// What to do about a timeout refused, whatever it was held to.
const TODO: &str = "Give the timeout more than no time, and no more than the detail says where it names a ceiling.";

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lunarlight_clock::Timeout;

    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        UNTIMED = "ACME-1" { status: 500, title: "No timeout", docs: "Check the settings." }
    }

    #[test]
    fn a_timeout_of_no_time_says_what_a_timeout_is() {
        let refused = Timeout::new(Duration::ZERO).unwrap_err();
        let problem = refused.explain(UNTIMED);
        assert_eq!(problem.code(), UNTIMED);
        assert_eq!(
            problem.what(),
            "A timeout could not be made for the time given."
        );
        assert_eq!(
            problem.means(),
            "Nothing was begun that would wait on it, so nothing was changed."
        );
        assert_eq!(problem.todo(), TODO);
        assert_eq!(problem.detail(), Some("a timeout is more than no time"));
    }

    #[test]
    fn a_timeout_past_its_ceiling_names_the_ceiling() {
        let most = Duration::from_millis(2_147_483_647);
        let refused = Timeout::within(Duration::MAX, most).unwrap_err();
        let problem = refused.explain(UNTIMED);
        assert_eq!(
            problem.todo(),
            "Give the timeout more than no time, and no more than the detail says where it names a ceiling."
        );
        assert_eq!(
            problem.detail(),
            Some("a timeout is more than no time and at most 2147483647 ms")
        );
    }
}
