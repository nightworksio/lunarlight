//! A host that is not one to reach, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::outward::Inward;

/// What it means that a request was stopped here.
const MEANS: &str = "Nothing was sent, so nothing was changed there.";

/// The same sentence as the error, with what to do about it. The internal
/// address is left out here as it is there.
impl Explain for Inward {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Nameless => "Give an address that starts with https:// and names a host.",
            Self::Addressed => "Take the user out of the address, and send it in a header.",
            Self::Unresolved(_) => "Check the name, and that names can be looked up from here.",
            Self::Nowhere => "Check the name, and where it is meant to lead.",
            Self::Internal(_) => {
                "Give an address on the internet, or allow internal ones if this is your own service."
            }
        };
        Problem::new(
            code,
            format!("The address may not be reached: {self}."),
            MEANS,
            todo,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use super::*;
    use crate::resolver::Unresolved;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        INWARD = "ACME-1" { status: 422, title: "Not reachable", docs: "Give another address." }
    }

    #[test]
    fn each_refusal_says_why_and_what_to_do() {
        for (why, what, todo) in [
            (
                Inward::Nameless,
                "The address may not be reached: it is not an http or https address with a host.",
                "Give an address that starts with https:// and names a host.",
            ),
            (
                Inward::Addressed,
                "The address may not be reached: it names a user, and a credential goes in a header.",
                "Take the user out of the address, and send it in a header.",
            ),
            (
                Inward::Unresolved(Unresolved("no answer".to_owned())),
                "The address may not be reached: its name could not be looked up: no answer.",
                "Check the name, and that names can be looked up from here.",
            ),
            (
                Inward::Nowhere,
                "The address may not be reached: its host stands for no address that may be reached.",
                "Check the name, and where it is meant to lead.",
            ),
            (
                Inward::Internal(IpAddr::V4(Ipv4Addr::LOCALHOST)),
                "The address may not be reached: its host stands for an address that is not on the internet.",
                "Give an address on the internet, or allow internal ones if this is your own service.",
            ),
        ] {
            let problem = why.explain(INWARD);
            assert_eq!(problem.code(), INWARD);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "Nothing was sent, so nothing was changed there."
            );
            assert_eq!(problem.todo(), todo);
        }
    }
}
