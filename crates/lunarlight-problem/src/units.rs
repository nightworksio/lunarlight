//! A text that is not a size, explained.
//!
//! Here and not beside the error, because `lunarlight-units` is in the
//! base layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_units::Error;

use crate::code::Code;
use crate::problem::{Explain, Problem};

/// The error is the kind of fault and holds nothing of the text, so its own
/// sentence is the detail, and what to do follows from the kind.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Ambiguous => {
                "Write the unit's symbol: kB, MB or GB for thousands, KiB, MiB or GiB for 1024s."
            }
            Self::Unit { .. } => {
                "Write the unit as one of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB."
            }
            Self::TooLarge => "Write a size of at most 8 EiB less a byte.",
            Self::PartialByte => "Write a whole number of bytes, or the size in a larger unit.",
            _ => {
                "Write a number, with a point and no comma for a fraction, then the unit, as 1.5 GB."
            }
        };
        Problem::new(
            code,
            "A size could not be read.",
            "Nothing is held to it.",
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
        }
    }
}
