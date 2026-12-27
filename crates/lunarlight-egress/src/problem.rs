//! A host that is not one to reach, a policy that cannot be kept, a proxy
//! that is not reached and a tunnel that is not opened, explained. A timeout of no time is `lunarlight-clock`'s, explained by
//! `lunarlight-problem`'s own `clock` feature.

use lunarlight_problem::{Code, Explain, Problem};

use crate::hosted::Unkept;
use crate::hosts::NotAHost;
use crate::list::{self, EntryFault};
use crate::origins::NotAnOrigin;
use crate::outward::Inward;
use crate::pins::PinListFault;
use crate::proxy::{NotAProxy, ProxyFault};
use crate::resolver::Unresolved;
use crate::tunnel::Refused;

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
            Self::OneLabel => {
                "Give an address on the internet, or name this host in the policy if it is your own service."
            }
            Self::Unlisted(_) => {
                "Give an address on a host the policy lists, or list the host if it is meant to be reached."
            }
            Self::Cleartext => {
                "Give a wss:// address, or allow cleartext if nobody else is on the network."
            }
            Self::Own(_) => {
                "Give the address of another host: what is sent to this one's own comes back to it."
            }
            // The secret's own problem says which it is and what binds it.
            Self::Misdirected(refused) => return refused.explain(code),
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
            Self::Deadline => {
                "Take the deadline out and keep a total for each request, or send this from a host that has a timer."
            }
        };
        Problem::new(
            code,
            format!("The policy cannot be kept: {self}."),
            UNKEPT,
            todo,
        )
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
        if self.reason() == EntryFault::Labels {
            return Problem::new(
                code,
                format!(
                    "Host number {} on the list is not a name of one label.",
                    self.place()
                ),
                UNLISTED,
                "Write it as one label, such as db, and leave out a longer name or an address, which is judged by where it leads.",
            );
        }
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

/// What it means that a proxy was not reached.
const UNPROXIED: &str =
    "No connection goes through the proxy, so nothing was sent through it or told to it.";

/// The same sentence as the error, which never names the URL nor anything
/// it holds, with what to do about it.
impl Explain for NotAProxy {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            ProxyFault::Unreadable => {
                "Write the proxy as a URL, such as https://proxy.example:3128."
            }
            ProxyFault::Scheme => "Give a proxy at an http or an https URL.",
            ProxyFault::InTheClear => {
                "Reach the proxy at an https URL, take the user out of its URL, or let the policy send it in the clear if whoever reads the network to the proxy may read it."
            }
            ProxyFault::User => {
                "Write the user without a colon, and the user and the password without control characters."
            }
        };
        Problem::new(
            code,
            format!("The proxy is not reached: {self}."),
            UNPROXIED,
            todo,
        )
    }
}

/// What it means that a tunnel was not opened.
const UNOPENED: &str = "No tunnel was opened, so nothing passed through it.";

/// The same sentence as the answer's body, which never names an internal
/// address nor what a resolver said, with what to do about it. A refusal of
/// the policy is told what to do as the policy's own refusal is.
impl Explain for Refused {
    fn explain(&self, code: Code) -> Problem {
        let asked = "Ask with a CONNECT request of HTTP/1 whose target is a host and a port alone, such as api.example:443.";
        let inward;
        let todo = match self {
            Self::Head
            | Self::Version
            | Self::Method
            | Self::Target
            | Self::Port
            | Self::Host(_) => asked,
            Self::Cut => "Send the whole head of the request before closing the connection.",
            Self::Late => "Send the head of the request as soon as the connection is made.",
            Self::TooLong => "Send a shorter head, with fewer or shorter fields.",
            Self::HostHeader => "Send one Host field, which names the host the tunnel goes to.",
            Self::Content => {
                "Send the CONNECT without content, and without a Content-Length or a Transfer-Encoding."
            }
            Self::UnlistedPort { .. } => {
                "Ask for a port the policy lists, or list the port if it is meant to be reached."
            }
            Self::Inward(why) => {
                inward = why.explain(code);
                inward.todo()
            }
            Self::Unreached => {
                "Check that the host is up and takes connections on that port, then try again."
            }
            Self::TimedOut => "Try again later, and check that the host is up.",
        };
        Problem::new(
            code,
            format!("The tunnel was not opened: {self}."),
            UNOPENED,
            todo,
        )
    }
}

/// What it means that a list of pins is not read.
const UNPINNED: &str = "No pin of the list is taken, so nothing is sent until it is read.";

/// What is wrong with the list, which a refusal adds its line to as the
/// detail, and never a part of it: a line that is no pin may be a key
/// pasted in its place.
impl Explain for PinListFault {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLarge { .. } | Self::TooMany { .. } => {
                "List the pins in use and the next, and take out those of certificates no service shows any more."
            }
            Self::NotAPin => {
                "Write each pin as the SHA-256 of a certificate's DER in 64 lower-case hexadecimal digits, one on each line, and start a comment with #."
            }
            Self::Duplicate => {
                "Take out the pin listed twice, or write the one it was meant to be."
            }
            Self::Empty => {
                "List the pin of the certificate the service shows, or take the pins out of the policy to trust the authorities."
            }
        };
        Problem::new(
            code,
            format!("The pins are not read: {self}."),
            UNPINNED,
            todo,
        )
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
    use crate::{Hosts, OneLabel, Origins};
    use lunarlight_http::HostName;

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
                Inward::OneLabel,
                "The address may not be reached: its host is a name of one label, which no host on the internet has.",
                "Give an address on the internet, or name this host in the policy if it is your own service.",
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
            (
                Inward::Own(IpAddr::V4(Ipv4Addr::new(192, 88, 99, 10))),
                "The address may not be reached: its host stands for an address of this host's own.",
                "Give the address of another host: what is sent to this one's own comes back to it.",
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
            (
                Unkept::Deadline,
                "Take the deadline out and keep a total for each request, or send this from a host that has a timer.",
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
    fn a_proxy_not_reached_says_why_and_what_to_do_and_nothing_of_its_url() {
        let policy = crate::Policy::STANDARD;
        let url = |text: &str| {
            lunarlight_secret::SecretText::secret(lunarlight_secret::Secret::new(text.to_owned()))
        };
        let cases = [
            (
                "http://proxy example",
                "its URL cannot be read",
                "Write the proxy as a URL",
            ),
            (
                "socks5://proxy.example",
                "a tunnel is asked of an http or https proxy alone",
                "Give a proxy at an http",
            ),
            (
                "http://user:hunter2@proxy.example",
                "its user would be sent in the clear, so it is reached over https or told no user",
                "Reach the proxy at an https URL",
            ),
            (
                "https://us%3Aer:hunter2@proxy.example",
                "its user cannot be sent",
                "Write the user without a colon",
            ),
        ];
        for (text, said, todo) in cases {
            let problem = policy.proxy_at(&url(text)).unwrap_err().explain(INWARD);
            assert_eq!(problem.code(), INWARD);
            assert_eq!(problem.what(), format!("The proxy is not reached: {said}."));
            assert_eq!(
                problem.means(),
                "No connection goes through the proxy, so nothing was sent through it or told to it."
            );
            assert!(problem.todo().starts_with(todo), "{}", problem.todo());
            assert!(!format!("{problem:?}").contains("hunter2"));
        }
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

        let longer = OneLabel::new(["db", "api.example"]).unwrap_err();
        let longer = longer.explain(INWARD);
        assert_eq!(longer.code(), INWARD);
        assert_eq!(
            longer.what(),
            "Host number 2 on the list is not a name of one label."
        );
        assert_eq!(
            longer.means(),
            "The list was not taken, so nothing is allowed by it."
        );
        assert_eq!(
            longer.todo(),
            "Write it as one label, such as db, and leave out a longer name or an address, which is judged by where it leads."
        );
        assert_eq!(longer.detail(), None);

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

    #[test]
    fn a_tunnel_not_opened_says_why_as_its_answer_does_and_what_to_do() {
        let asked = "Ask with a CONNECT request of HTTP/1 whose target is a host and a port alone, such as api.example:443.";
        let unhosted = Refused::Host(HostName::new("a b").unwrap_err());
        for (refused, todo) in [
            (Refused::Head, asked),
            (Refused::Version, asked),
            (Refused::Method, asked),
            (Refused::Target, asked),
            (Refused::Port, asked),
            (unhosted, asked),
            (
                Refused::Cut,
                "Send the whole head of the request before closing the connection.",
            ),
            (
                Refused::Late,
                "Send the head of the request as soon as the connection is made.",
            ),
            (
                Refused::TooLong,
                "Send a shorter head, with fewer or shorter fields.",
            ),
            (
                Refused::HostHeader,
                "Send one Host field, which names the host the tunnel goes to.",
            ),
            (
                Refused::Content,
                "Send the CONNECT without content, and without a Content-Length or a Transfer-Encoding.",
            ),
            (
                Refused::UnlistedPort {
                    host: "api.out-there".to_owned(),
                    port: 25,
                },
                "Ask for a port the policy lists, or list the port if it is meant to be reached.",
            ),
            (
                Refused::Inward(Inward::Cleartext),
                "Give a wss:// address, or allow cleartext if nobody else is on the network.",
            ),
            (
                Refused::Unreached,
                "Check that the host is up and takes connections on that port, then try again.",
            ),
            (
                Refused::TimedOut,
                "Try again later, and check that the host is up.",
            ),
        ] {
            let problem = refused.explain(INWARD);
            assert_eq!(problem.code(), INWARD);
            assert_eq!(
                problem.what(),
                format!("The tunnel was not opened: {refused}.")
            );
            assert_eq!(
                problem.means(),
                "No tunnel was opened, so nothing passed through it."
            );
            assert_eq!(problem.todo(), todo, "{refused:?}");
        }
        // What the resolver said is no more in the problem than in the
        // answer: it may name the network's nameservers.
        let unresolved = Refused::Inward(Inward::Unresolved(Unresolved::new("ns1.corp")));
        let problem = unresolved.explain(INWARD);
        assert_eq!(
            problem.what(),
            "The tunnel was not opened: the tunnel's host could not be looked up."
        );
        assert_eq!(problem.detail(), None);
        assert!(!format!("{problem:?}").contains("ns1.corp"));
    }

    #[test]
    fn a_misdirected_secret_is_explained_as_the_secret_s_own_problem() {
        let key: lunarlight_secret::Secret<String> =
            lunarlight_secret::Secret::named("API_KEY", "tok-4f9a");
        let key = key.only_to(["api.example"]).unwrap();
        let refused = key.misdirected(Some("evil.example"), true).unwrap();
        let why = Inward::Misdirected(refused.clone());
        assert_eq!(why.to_string(), refused.to_string());
        let (problem, own) = (why.explain(INWARD), refused.explain(INWARD));
        assert_eq!(problem.what(), own.what());
        assert_eq!(problem.todo(), own.todo());
        assert_eq!(problem.detail(), own.detail());
    }

    #[test]
    fn a_list_of_pins_not_read_says_why_and_its_line_and_nothing_of_it() {
        let pasted = "# in use\n-----BEGIN PRIVATE KEY-----\n";
        let problem = crate::Pin::list(pasted).unwrap_err().explain(INWARD);
        assert_eq!(problem.code(), INWARD);
        assert_eq!(
            problem.what(),
            "The pins are not read: the line is not 64 lower-case hexadecimal digits."
        );
        assert_eq!(
            problem.detail(),
            Some("line 2: the line is not 64 lower-case hexadecimal digits")
        );
        assert!(!format!("{problem:?}").contains("PRIVATE"));
        for (fault, todo) in [
            (PinListFault::TooLarge { limit: 1 }, "List the pins in use"),
            (PinListFault::TooMany { limit: 1 }, "List the pins in use"),
            (PinListFault::NotAPin, "Write each pin"),
            (PinListFault::Duplicate, "Take out the pin listed twice"),
            (PinListFault::Empty, "List the pin of the certificate"),
        ] {
            let problem = fault.explain(INWARD);
            assert_eq!(problem.means(), UNPINNED);
            assert!(problem.todo().starts_with(todo), "{}", problem.todo());
        }
    }
}
