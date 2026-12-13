//! A host that is not one to reach, a policy that cannot be kept, and a
//! timeout of no time, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::hosted::Unkept;
use crate::hosts::NotAHost;
use crate::list::{self, EntryFault};
use crate::origins::NotAnOrigin;
use crate::outward::Inward;
use crate::resolver::Unresolved;
use crate::timeout::NoTimeout;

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
            Self::SpecialUse(_) => {
                "Give an address on the internet, or allow internal ones if this name is your own service's."
            }
            Self::Unlisted(_) => {
                "Give an address on a host the policy lists, or list the host if it is meant to be reached."
            }
            Self::Cleartext => {
                "Give a wss:// address, or allow cleartext if nobody else is on the network."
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

/// What it means that a policy is not taken.
const UNKEPT: &str = "Nothing can be sent until the policy is changed.";

impl Explain for Unkept {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Names => {
                "Leave names unchecked if the network itself refuses internal addresses, or allow them if this calls only your own services."
            }
            Self::SpecialUse => {
                "Have special-use names refused, or allow internal addresses if this calls only your own services."
            }
            Self::Pins => "Take the pins out, or send this from a host that can keep them.",
            Self::Roots => "Take the authorities out, or send this from a host that can add them.",
            Self::Identity => {
                "Take the client's certificate out, or send this from a host that can show it."
            }
            Self::Proxy => "Take the proxy out, or send this from a host that can use one.",
        };
        Problem::new(
            code,
            format!("The policy cannot be kept: {self}."),
            UNKEPT,
            todo,
        )
    }
}

/// A timeout is the program's own choice, so the fault is its to change; a
/// policy without one is not made, so nothing is sent under it.
impl Explain for NoTimeout {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A timeout could not be made for the time given.",
            UNKEPT,
            "Give the timeout more than no time.",
        )
        .with_detail(&self.to_string())
    }
}

/// A name that could not be looked up is not a name that stands for
/// nothing: nobody could say where it leads, so the request stayed here.
impl Explain for Unresolved {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The name of the host could not be looked up.",
            MEANS,
            "Check the name, and that names can be looked up from here, then try again.",
        )
        .with_detail(self.reason())
    }
}

/// What it means that a list was not taken.
const UNLISTED: &str = "The list was not taken, so nothing is allowed by it.";

/// The place of the entry and never the entry, as the error has it, and
/// what is wrong with it as the detail where the error says more.
impl Explain for NotAHost {
    fn explain(&self, code: Code) -> Problem {
        let problem = Problem::new(
            code,
            format!(
                "Host number {} on the list is not a name or an address on its own.",
                self.place()
            ),
            UNLISTED,
            "Write it as a host name of letters, digits and hyphens, such as api.example, or as an address, without a scheme, a port, a path or a wildcard; a name in another script in its ASCII form (xn--).",
        );
        detailed(problem, self.reason(), self.at())
    }
}

/// The place of the entry and never the entry, as the error has it, and
/// what is wrong with it as the detail where the error says more.
impl Explain for NotAnOrigin {
    fn explain(&self, code: Code) -> Problem {
        let problem = Problem::new(
            code,
            format!(
                "Origin number {} on the list is not a scheme and a host on their own.",
                self.place()
            ),
            UNLISTED,
            "Write it as a URL begins, such as https://cdn.example or https://cdn.example:8443, without a user, a path or a wildcard; a name in another script in its ASCII form (xn--).",
        );
        detailed(problem, self.reason(), self.at())
    }
}

/// `problem` with what is wrong with an entry as its detail, a sentence of
/// its own, where the fault says more than that the entry is refused.
fn detailed(problem: Problem, fault: EntryFault, at: usize) -> Problem {
    match list::detail(fault, at) {
        Some(detail) => {
            let mut letters = detail.chars();
            let first = letters.next().map(|first| first.to_uppercase().to_string());
            let sentence = format!("{}{}.", first.unwrap_or_default(), letters.as_str());
            problem.with_detail(&sentence)
        }
        None => problem,
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use super::*;
    use crate::{Hosts, Origins};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        INWARD = "ACME-1" { status: 422, title: "Not reachable", docs: "Give another address." }
    }

    #[test]
    fn each_refusal_says_why_and_what_to_do() {
        for (why, what, todo) in [
            (
                Inward::Nameless,
                "The address may not be reached: it is not a web address with a host.",
                "Give an address that starts with https:// and names a host.",
            ),
            (
                Inward::Addressed,
                "The address may not be reached: it names a user, and a credential goes in a header.",
                "Take the user out of the address, and send it in a header.",
            ),
            (
                Inward::Unresolved(Unresolved::new("no answer")),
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
            (
                Inward::SpecialUse("local"),
                "The address may not be reached: its host is a special-use name, which leads nowhere on the internet.",
                "Give an address on the internet, or allow internal ones if this name is your own service's.",
            ),
            (
                Inward::Unlisted("cdn.example".to_owned()),
                "The address may not be reached: its host is not one the policy lists.",
                "Give an address on a host the policy lists, or list the host if it is meant to be reached.",
            ),
            (
                Inward::Cleartext,
                "The address may not be reached: it is not secured, so no secret is sent in its handshake.",
                "Give a wss:// address, or allow cleartext if nobody else is on the network.",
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

    #[test]
    fn each_policy_that_cannot_be_kept_says_what_to_change() {
        for (unkept, todo) in [
            (
                Unkept::Names,
                "Leave names unchecked if the network itself refuses internal addresses, or allow them if this calls only your own services.",
            ),
            (
                Unkept::SpecialUse,
                "Have special-use names refused, or allow internal addresses if this calls only your own services.",
            ),
            (
                Unkept::Pins,
                "Take the pins out, or send this from a host that can keep them.",
            ),
            (
                Unkept::Roots,
                "Take the authorities out, or send this from a host that can add them.",
            ),
            (
                Unkept::Identity,
                "Take the client's certificate out, or send this from a host that can show it.",
            ),
            (
                Unkept::Proxy,
                "Take the proxy out, or send this from a host that can use one.",
            ),
        ] {
            let problem = unkept.explain(INWARD);
            assert_eq!(problem.code(), INWARD);
            assert_eq!(
                problem.what(),
                format!("The policy cannot be kept: {unkept}.")
            );
            assert_eq!(
                problem.means(),
                "Nothing can be sent until the policy is changed."
            );
            assert_eq!(problem.todo(), todo);
        }
    }

    #[test]
    fn a_timeout_of_no_time_says_what_a_timeout_is() {
        let problem = NoTimeout.explain(INWARD);
        assert_eq!(problem.code(), INWARD);
        assert_eq!(
            problem.what(),
            "A timeout could not be made for the time given."
        );
        assert_eq!(
            problem.means(),
            "Nothing can be sent until the policy is changed."
        );
        assert_eq!(problem.todo(), "Give the timeout more than no time.");
        assert_eq!(problem.detail(), Some("a timeout is more than no time"));
    }

    #[test]
    fn a_name_that_was_not_looked_up_keeps_the_resolver_s_account_as_detail() {
        let problem = Unresolved::new("the resolver timed out").explain(INWARD);
        assert_eq!(problem.code(), INWARD);
        assert_eq!(
            problem.what(),
            "The name of the host could not be looked up."
        );
        assert_eq!(
            problem.means(),
            "Nothing was sent, so nothing was changed there."
        );
        assert_eq!(
            problem.todo(),
            "Check the name, and that names can be looked up from here, then try again."
        );
        assert_eq!(problem.detail(), Some("the resolver timed out"));
    }

    #[test]
    fn an_entry_that_is_none_is_named_by_its_place_and_told_how_it_is_written() {
        let listed = ["api.example", "cdn.example", "https://api.example/v1"];
        let host = Hosts::new(listed).unwrap_err().explain(INWARD);
        assert_eq!(host.code(), INWARD);
        assert_eq!(
            host.what(),
            "Host number 3 on the list is not a name or an address on its own."
        );
        assert_eq!(
            host.means(),
            "The list was not taken, so nothing is allowed by it."
        );
        assert_eq!(
            host.todo(),
            "Write it as a host name of letters, digits and hyphens, such as api.example, or as an address, without a scheme, a port, a path or a wildcard; a name in another script in its ASCII form (xn--)."
        );
        assert_eq!(
            host.detail(),
            Some(
                "The host name holds a character other than a letter, digit, hyphen or dot, at byte 5."
            )
        );

        let listed = std::iter::repeat_n("https://cdn.example", 11).chain(["cdn.example"]);
        let origin = Origins::new(listed).unwrap_err().explain(INWARD);
        assert_eq!(origin.code(), INWARD);
        assert_eq!(
            origin.what(),
            "Origin number 12 on the list is not a scheme and a host on their own."
        );
        assert_eq!(
            origin.means(),
            "The list was not taken, so nothing is allowed by it."
        );
        assert_eq!(
            origin.todo(),
            "Write it as a URL begins, such as https://cdn.example or https://cdn.example:8443, without a user, a path or a wildcard; a name in another script in its ASCII form (xn--)."
        );
        assert_eq!(origin.detail(), None);

        let named = Origins::new(["https://a_b.example"])
            .unwrap_err()
            .explain(INWARD);
        assert_eq!(
            named.detail(),
            Some(
                "The host name holds a character other than a letter, digit, hyphen or dot, at byte 9."
            )
        );
    }
}
