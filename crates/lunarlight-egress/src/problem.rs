//! A host that is not one to reach, a policy that cannot be kept, a proxy
//! that is not reached and a tunnel that is not opened, explained. A timeout
//! of no time is `lunarlight-clock`'s, explained by `lunarlight-problem`'s own
//! `clock` feature.

use std::fmt::{self, Write as _};

use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::{Message, Said, Says, Sentence};

use crate::explained;
use crate::hosted::HostedError;
use crate::hosts::NotAHost;
use crate::list::{self, EntryFault};
use crate::login::LoginError;
use crate::origins::NotAnOrigin;
use crate::outward::InwardError;
use crate::pins::PinListFault;
use crate::proxy::{NotAProxy, ProxyFault};
use crate::resolver::ResolverError;
use crate::tunnel::{TunnelError, looked_up};

/// What to do about a refusal of the policy.
fn instead(why: &InwardError) -> Sentence<'static> {
    match why {
        InwardError::Nameless => explained::explained_inward_nameless(),
        InwardError::Addressed => explained::explained_inward_addressed(),
        InwardError::Unresolved(_) => explained::explained_inward_unresolved(),
        InwardError::Nowhere => explained::explained_inward_nowhere(),
        InwardError::Internal(_) => explained::explained_inward_internal(),
        InwardError::SpecialUse(_) => explained::explained_inward_special_use(),
        InwardError::OneLabel => explained::explained_inward_one_label(),
        InwardError::Unlisted(_) => explained::explained_inward_unlisted(),
        InwardError::Cleartext => explained::explained_inward_cleartext(),
        InwardError::Own(_) => explained::explained_inward_own(),
        // As the secret's own problem says it.
        InwardError::Misdirected(_) => explained::explained_tunnel_misdirected(),
    }
}

/// The same sentence as the error, with what to do about it. The internal
/// address is left out here as it is there.
impl Explain for InwardError {
    fn explain(&self, code: Code) -> Problem {
        // The secret's own problem says which it is and what binds it.
        if let Self::Misdirected(refused) = self {
            return refused.explain(code);
        }
        let means = explained::explained_inward_means();
        let todo = instead(self);
        // A resolver's words are private in the refusal, which is then no
        // sentence, and whoever is told this one asked for the request.
        let why = match Sentence::of(self.message()) {
            Some(why) => why,
            None => explained::explained_unresolved_what(),
        };
        let what = match self {
            Self::Unresolved(names) => explained::explained_inward_unresolved_what(names.reason()),
            _ => explained::explained_inward_what(&why),
        };
        Problem::saying(code, &what, &means, &todo)
    }
}

impl Explain for HostedError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Names => explained::explained_unkept_names(),
            Self::SpecialUse => explained::explained_unkept_special_use(),
            Self::Pins => explained::explained_unkept_pins(),
            Self::Roots => explained::explained_unkept_roots(),
            Self::Identity => explained::explained_unkept_identity(),
            Self::Proxy => explained::explained_unkept_proxy(),
            Self::Deadline => explained::explained_unkept_deadline(),
        };
        let why = self.sentence();
        let what = explained::explained_unkept_what(&why);
        Problem::saying(code, &what, &explained::explained_unkept_means(), &todo)
    }
}

/// A name that could not be looked up is not a name that stands for
/// nothing: nobody could say where it leads, so the request stayed here.
impl Explain for ResolverError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &explained::explained_unresolved_what(),
            &explained::explained_inward_means(),
            &explained::explained_unresolved_todo(),
        )
        .with_detail(self.reason())
    }
}

/// The place of the entry and never the entry, as the error has it, and
/// what is wrong with it as the detail where the error says more.
impl Explain for NotAHost {
    fn explain(&self, code: Code) -> Problem {
        if self.reason() == EntryFault::Labels {
            return Problem::saying(
                code,
                &explained::explained_listed_labels_what(self.place()),
                &explained::explained_listed_means(),
                &explained::explained_listed_labels_todo(),
            );
        }
        let problem = Problem::saying(
            code,
            &explained::explained_listed_host_what(self.place()),
            &explained::explained_listed_means(),
            &explained::explained_listed_host_todo(),
        );
        detailed(problem, self.reason(), self.at())
    }
}

/// The place of the entry and never the entry, as the error has it, and
/// what is wrong with it as the detail where the error says more.
impl Explain for NotAnOrigin {
    fn explain(&self, code: Code) -> Problem {
        let problem = Problem::saying(
            code,
            &explained::explained_listed_origin_what(self.place()),
            &explained::explained_listed_means(),
            &explained::explained_listed_origin_todo(),
        );
        detailed(problem, self.reason(), self.at())
    }
}

/// The same sentence as the error, which never names the URL nor anything
/// it holds, with what to do about it.
impl Explain for NotAProxy {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            ProxyFault::Unreadable => explained::explained_proxy_unreadable(),
            ProxyFault::Scheme => explained::explained_proxy_scheme(),
            ProxyFault::InTheClear => explained::explained_proxy_in_the_clear(),
            ProxyFault::User => explained::explained_proxy_user(),
        };
        let why = self.reason().sentence();
        let what = explained::explained_proxy_what(&why);
        Problem::saying(code, &what, &explained::explained_proxy_means(), &todo)
    }
}

/// The same sentence as the error, which holds nothing of the login, with
/// what to do about it.
impl Explain for LoginError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::NoUser | Self::NoPassword => explained::explained_login_filled(),
            Self::Colon | Self::Control => explained::explained_login_sendable(),
        };
        let why = self.sentence();
        let what = explained::explained_login_what(&why);
        Problem::saying(code, &what, &explained::explained_login_means(), &todo)
    }
}

/// The same sentence as the answer's body, which never names an internal
/// address nor what a resolver said, with what to do about it. A refusal of
/// the policy for what the host stands for is told one thing to do whatever
/// it stood for, as its answer is; another is told what to do as the
/// policy's own refusal is.
impl Explain for TunnelError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Head
            | Self::Version
            | Self::Method
            | Self::Target
            | Self::Port
            | Self::Host(_) => explained::explained_tunnel_ask(),
            Self::Login => explained::explained_tunnel_login(),
            Self::Cut => explained::explained_tunnel_cut(),
            Self::Late => explained::explained_tunnel_late(),
            Self::TooLong => explained::explained_tunnel_too_long(),
            Self::HostHeader => explained::explained_tunnel_host_header(),
            Self::Content => explained::explained_tunnel_content(),
            Self::UnlistedPort { .. } => explained::explained_tunnel_unlisted_port(),
            Self::Inward(why) if looked_up(why) => explained::explained_tunnel_refused(),
            Self::Inward(why) => instead(why),
            Self::Unreached => explained::explained_tunnel_unreached(),
            Self::TimedOut => explained::explained_tunnel_timed_out(),
        };
        let why = self.sentence();
        let what = explained::explained_tunnel_what(&why);
        Problem::saying(code, &what, &explained::explained_tunnel_means(), &todo)
    }
}

/// What is wrong with the list, which a refusal adds its line to as the
/// detail, and never a part of it: a line that is no pin may be a key
/// pasted in its place.
impl Explain for PinListFault {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLarge { .. } | Self::TooMany { .. } => explained::explained_pins_larger(),
            Self::NotAPin => explained::explained_pins_not_a_pin(),
            Self::Duplicate => explained::explained_pins_duplicate(),
            Self::Empty => explained::explained_pins_empty(),
        };
        let why = self.sentence();
        let what = explained::explained_pins_what(&why);
        Problem::saying(code, &what, &explained::explained_pins_means(), &todo)
    }
}

/// What is wrong with an entry, which English writes as a sentence of its own,
/// with a capital and a full stop.
struct Detail(Message<'static>);

impl fmt::Display for Detail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let detail = self.0.to_string();
        let mut letters = detail.chars();
        for first in letters.next().into_iter().flat_map(char::to_uppercase) {
            f.write_char(first)?;
        }
        write!(f, "{}.", letters.as_str())
    }
}

impl Says for Detail {
    fn said(&self) -> Said<'_> {
        self.0.said()
    }
}

/// `problem` with what is wrong with an entry as its detail, where the fault
/// says more than that the entry is refused.
fn detailed(problem: Problem, fault: EntryFault, at: usize) -> Problem {
    match list::detail(fault, at) {
        Some(detail) => problem.detailed(&Detail(detail)),
        None => problem,
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use super::*;
    use crate::{Hosts, OneLabel, Origins};
    use lunarlight_http::HostName;

    const UNPINNED: &str = "No pin of the list is taken, so nothing is sent until it is read.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        INWARD = "ACME-1" { status: 422, title: "Not reachable", docs: "Give another address." }
    }

    #[test]
    fn each_refusal_says_why_and_what_to_do() {
        for (why, what, todo) in [
            (
                InwardError::Nameless,
                "The address may not be reached: it is not a web address with a host.",
                "Give an address that starts with https:// and names a host.",
            ),
            (
                InwardError::Addressed,
                "The address may not be reached: it names a user, and a credential goes in a header.",
                "Take the user out of the address, and send it in a header.",
            ),
            (
                InwardError::Unresolved(ResolverError::new("no answer")),
                "The address may not be reached: its name could not be looked up: no answer.",
                "Check the name, and that names can be looked up from here.",
            ),
            (
                InwardError::Nowhere,
                "The address may not be reached: its host stands for no address that may be reached.",
                "Check the name, and where it is meant to lead.",
            ),
            (
                InwardError::Internal(IpAddr::V4(Ipv4Addr::LOCALHOST)),
                "The address may not be reached: its host stands for an address that is not on the internet.",
                "Give an address on the internet, or allow internal ones if this is your own service.",
            ),
            (
                InwardError::SpecialUse("local"),
                "The address may not be reached: its host is a special-use name, which leads nowhere on the internet.",
                "Give an address on the internet, or allow internal ones if this name is your own service's.",
            ),
            (
                InwardError::OneLabel,
                "The address may not be reached: its host is a name of one label, which no host on the internet has.",
                "Give an address on the internet, or name this host in the policy if it is your own service.",
            ),
            (
                InwardError::Unlisted("cdn.example".to_owned()),
                "The address may not be reached: its host is not one the policy lists.",
                "Give an address on a host the policy lists, or list the host if it is meant to be reached.",
            ),
            (
                InwardError::Cleartext,
                "The address may not be reached: it is not secured, so no secret is sent in its handshake.",
                "Give a wss:// address, or allow cleartext if nobody else is on the network.",
            ),
            (
                InwardError::Own(IpAddr::V4(Ipv4Addr::new(192, 88, 99, 10))),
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
                HostedError::Names,
                "Leave names unchecked if the network itself refuses internal addresses, or allow them if this calls only your own services.",
            ),
            (
                HostedError::SpecialUse,
                "Have special-use names refused, or allow internal addresses if this calls only your own services.",
            ),
            (
                HostedError::Pins,
                "Take the pins out, or send this from a host that can keep them.",
            ),
            (
                HostedError::Roots,
                "Take the authorities out, or send this from a host that can add them.",
            ),
            (
                HostedError::Identity,
                "Take the client's certificate out, or send this from a host that can show it.",
            ),
            (
                HostedError::Proxy,
                "Take the proxy out, or send this from a host that can use one.",
            ),
            (
                HostedError::Deadline,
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
        let problem = ResolverError::new("the resolver timed out").explain(INWARD);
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
        assert_eq!(
            host.detail_said().map(|said| said.id().to_owned()),
            Some("said.joined.at_byte".to_owned())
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

    #[test]
    fn a_tunnel_not_opened_says_why_as_its_answer_does_and_what_to_do() {
        let asked = "Ask with a CONNECT request of HTTP/1 whose target is a host and a port alone, such as api.example:443.";
        let unhosted = TunnelError::Host(HostName::new("a b").unwrap_err());
        for (refused, todo) in [
            (TunnelError::Head, asked),
            (TunnelError::Version, asked),
            (TunnelError::Method, asked),
            (TunnelError::Target, asked),
            (TunnelError::Port, asked),
            (unhosted, asked),
            (
                TunnelError::Login,
                "Send a Proxy-Authorization of HTTP Basic, with a user and a password the proxy lets in.",
            ),
            (
                TunnelError::Cut,
                "Send the whole head of the request before closing the connection.",
            ),
            (
                TunnelError::Late,
                "Send the head of the request as soon as the connection is made.",
            ),
            (
                TunnelError::TooLong,
                "Send a shorter head, with fewer or shorter fields.",
            ),
            (
                TunnelError::HostHeader,
                "Send one Host field, which names the host the tunnel goes to.",
            ),
            (
                TunnelError::Content,
                "Send the CONNECT without content, and without a Content-Length or a Transfer-Encoding.",
            ),
            (
                TunnelError::UnlistedPort {
                    host: "api.out-there".to_owned(),
                    port: 25,
                },
                "Ask for a port the policy lists, or list the port if it is meant to be reached.",
            ),
            (
                TunnelError::Inward(InwardError::Cleartext),
                "Give a wss:// address, or allow cleartext if nobody else is on the network.",
            ),
            (
                TunnelError::Unreached,
                "Check that the host is up and takes connections on that port, then try again.",
            ),
            (
                TunnelError::TimedOut,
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
        // answer: it may name the network's nameservers. Nor what the host
        // stands for: each refusal for it is explained alike.
        let address = IpAddr::from([10, 0, 0, 7]);
        for refused in [
            TunnelError::Inward(InwardError::Unresolved(ResolverError::new("ns1.corp"))),
            TunnelError::Inward(InwardError::Nowhere),
            TunnelError::Inward(InwardError::Internal(address)),
            TunnelError::Inward(InwardError::Own(address)),
        ] {
            let problem = refused.explain(INWARD);
            assert_eq!(
                problem.what(),
                "The tunnel was not opened: the tunnel may not be opened to that host."
            );
            assert_eq!(problem.detail(), None);
            assert_eq!(
                problem.todo(),
                "Ask for a host on the internet that the policy lets a tunnel reach."
            );
            assert!(!format!("{problem:?}").contains("ns1.corp"));
            assert!(!format!("{problem:?}").contains("10.0.0.7"));
        }
    }

    #[test]
    fn a_login_not_taken_says_why_and_what_to_do_and_nothing_of_it() {
        let filled = "Give the login a user and a password.";
        let sendable = "Write the user without a colon, and the user and the password without control characters.";
        for (refused, todo) in [
            (LoginError::NoUser, filled),
            (LoginError::NoPassword, filled),
            (LoginError::Colon, sendable),
            (LoginError::Control, sendable),
        ] {
            let problem = refused.explain(INWARD);
            assert_eq!(problem.code(), INWARD);
            assert_eq!(
                problem.what(),
                format!("The login is not taken: {refused}.")
            );
            assert_eq!(problem.means(), "Nobody is let in by it.");
            assert_eq!(problem.todo(), todo);
        }
    }

    #[test]
    fn a_misdirected_secret_is_explained_as_the_secret_s_own_problem() {
        let key: lunarlight_secret::Secret<String> =
            lunarlight_secret::Secret::named("API_KEY", "tok-4f9a");
        let key = key.only_to(["api.example"]).unwrap();
        let refused = key.misdirected(Some("evil.example"), true).unwrap();
        let why = InwardError::Misdirected(refused.clone());
        assert_eq!(why.to_string(), refused.to_string());
        let (problem, own) = (why.explain(INWARD), refused.explain(INWARD));
        let tunnel = TunnelError::Inward(why).explain(INWARD);
        assert_eq!(tunnel.todo(), own.todo());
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
            (PinListFault::TooLarge { most: 1 }, "List the pins in use"),
            (PinListFault::TooMany { most: 1 }, "List the pins in use"),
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
