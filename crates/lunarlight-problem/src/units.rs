//! A text that is not a size, a length of time or a rate, explained.
//!
//! Here and not beside the error, because `lunarlight-units` is in the
//! base layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_units::Error;
use lunarlight_units::time;

use crate::code::Code;
use crate::messages;
use crate::problem::{Explain, Problem};

/// The error is the kind of fault and holds nothing of the text, so its own
/// sentence is the detail, and what to do follows from the kind.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Ambiguous => messages::units_size_todo_ambiguous(),
            Self::Unit { .. } => messages::units_size_todo_unit(),
            Self::TooLarge => messages::units_size_todo_too_large(),
            Self::PartialByte => messages::units_size_todo_partial_byte(),
            _ => messages::units_size_todo_other(),
        };
        let what = messages::units_size_what();
        Problem::saying(code, &what, &messages::units_means(), &todo).detailed(self)
    }
}

/// As a size's: the error's own sentence is the detail, and what to do
/// follows from the kind.
impl Explain for time::Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Ambiguous | Self::Unit { .. } => messages::units_time_todo_unit(),
            Self::TooLarge => messages::units_time_todo_too_large(),
            Self::Rate | Self::Zero | Self::TooMany => messages::units_time_todo_rate(),
            _ => messages::units_time_todo_other(),
        };
        let what = messages::units_time_what();
        Problem::saying(code, &what, &messages::units_means(), &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        NO_SIZE = "ACME-1" { status: 422, title: "No size", docs: "Write it again." }
    }

    #[test]
    fn each_text_refused_says_why_and_what_to_do() {
        let written =
            "Write a number, with a point and no comma for a fraction, then the unit, as 1.5 GB.";
        for (error, todo) in [
            (
                Error::Ambiguous,
                "Write the unit's symbol: kB, MB or GB for thousands, KiB, MiB or GiB for 1024s.",
            ),
            (
                Error::Unit { meant: None },
                "Write the unit as one of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB.",
            ),
            (
                Error::TooLarge,
                "Write a size of at most 8 EiB less a byte.",
            ),
            (
                Error::PartialByte,
                "Write a whole number of bytes, or the size in a larger unit.",
            ),
            (Error::Number, written),
            (Error::Places, written),
            (Error::Empty, written),
            (Error::TooLong, written),
        ] {
            let problem = error.explain(NO_SIZE);
            assert_eq!(problem.code(), NO_SIZE);
            assert_eq!(problem.what(), "A size could not be read.");
            assert_eq!(problem.means(), "Nothing is held to it.");
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }

    #[test]
    fn each_length_or_rate_refused_says_why_and_what_to_do() {
        let unit =
            "Write the unit as one of ms, s, m, h, d and w, in small letters: m is a minute.";
        let rate = "Write a count from 1 to 4294967295, a slash and a unit, as 120/m.";
        let written = "Write a whole number, with no point, then the unit, as 90m.";
        for (error, todo) in [
            (time::Error::Ambiguous, unit),
            (time::Error::Unit { meant: Some("h") }, unit),
            (
                time::Error::TooLarge,
                "Write a length of time of at most 9007199254740991 milliseconds.",
            ),
            (time::Error::Rate, rate),
            (time::Error::Zero, rate),
            (time::Error::TooMany, rate),
            (time::Error::Number, written),
            (time::Error::Empty, written),
            (time::Error::TooLong, written),
        ] {
            let problem = error.explain(NO_SIZE);
            assert_eq!(problem.code(), NO_SIZE);
            assert_eq!(
                problem.what(),
                "A length of time or a rate could not be read."
            );
            assert_eq!(problem.means(), "Nothing is held to it.");
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(
                problem.detail_said().map(lunarlight_said::Said::json),
                Some(error.said().json())
            );
        }
    }
}
