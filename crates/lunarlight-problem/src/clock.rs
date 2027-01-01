//! A timeout that could not be made, explained.
//!
//! Here and not beside the error, because `lunarlight-clock` is in the
//! base layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_clock::NoTimeout;
use lunarlight_said::Lasting;

use crate::code::Code;
use crate::messages;
use crate::problem::{Explain, Problem};

/// A timeout is the program's own choice, so the fault is its to change;
/// no timeout was made, so nothing was begun that would wait on it. The
/// error's own sentence is the detail, and names the ceiling where the
/// timeout was held to one, as a message of this crate's catalog.
impl Explain for NoTimeout {
    fn explain(&self, code: Code) -> Problem {
        let problem = Problem::saying(
            code,
            &messages::clock_what(),
            &messages::clock_means(),
            &messages::clock_todo(),
        );
        // In milliseconds where the ceiling is a whole number of them, as
        // a service writes one, and as a length of time where not.
        match self.most() {
            None => problem.detailed(&messages::clock_detail_untimed()),
            Some(most) if most.subsec_nanos() % 1_000_000 == 0 => {
                let millis = u64::try_from(most.as_millis()).unwrap_or(u64::MAX);
                problem.detailed(&messages::clock_detail_millis(millis))
            }
            Some(most) => problem.detailed(&messages::clock_detail_lasting(Lasting::of(most))),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lunarlight_clock::Timeout;
    use lunarlight_said::Said;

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
        assert_eq!(problem.detail(), Some("a timeout is more than no time"));
        let said = problem.detail_said().map(Said::id);
        assert_eq!(said, Some("problem.clock.detail.untimed"));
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
        let said = problem.detail_said().map(Said::id);
        assert_eq!(said, Some("problem.clock.detail.millis"));
    }

    #[test]
    fn a_ceiling_finer_than_a_millisecond_is_written_in_seconds() {
        let most = Duration::from_micros(1_500);
        let refused = Timeout::within(Duration::MAX, most).unwrap_err();
        let problem = refused.explain(UNTIMED);
        assert_eq!(
            problem.detail(),
            Some("a timeout is more than no time and at most 0.0015 seconds")
        );
        assert_eq!(problem.detail(), Some(refused.to_string().as_str()));
        let said = problem.detail_said().map(Said::id);
        assert_eq!(said, Some("problem.clock.detail.lasting"));
    }
}
