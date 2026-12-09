//! A text that is not an address or a range, explained.
//!
//! Here and not beside the error, because `lunarlight-ip` is in the base
//! layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_ip::Error;

use crate::code::Code;
use crate::problem::{Explain, Problem};

/// The error is the kind of fault and holds nothing of the text, so its own
/// sentence is the detail, and what to do follows from the kind.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Zone => {
                "Leave out the `%` and the zone after it, or list the address on the link it names."
            }
            Self::HostBits => {
                "Write the range from its first address, or write the one address alone."
            }
            Self::Prefix => {
                "Write the prefix as a whole number, at most 32 for IPv4 and 128 for IPv6."
            }
            _ => {
                "Write it as four numbers from 0 to 255 parted by dots, or as IPv6 without brackets."
            }
        };
        Problem::new(
            code,
            "An IP address or range could not be read.",
            "Nothing is matched by it.",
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
        NO_ADDRESS = "ACME-1" { status: 422, title: "No address", docs: "Write it again." }
    }

    #[test]
    fn each_text_refused_says_why_and_what_to_do() {
        let written =
            "Write it as four numbers from 0 to 255 parted by dots, or as IPv6 without brackets.";
        for (error, todo) in [
            (
                Error::Zone,
                "Leave out the `%` and the zone after it, or list the address on the link it names.",
            ),
            (
                Error::HostBits,
                "Write the range from its first address, or write the one address alone.",
            ),
            (
                Error::Prefix,
                "Write the prefix as a whole number, at most 32 for IPv4 and 128 for IPv6.",
            ),
            (Error::Address, written),
            (Error::Empty, written),
            (Error::TooLong, written),
        ] {
            let problem = error.explain(NO_ADDRESS);
            assert_eq!(problem.code(), NO_ADDRESS);
            assert_eq!(problem.what(), "An IP address or range could not be read.");
            assert_eq!(problem.means(), "Nothing is matched by it.");
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
