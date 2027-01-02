//! A host of one label: refused unasked where a policy lets requests out on
//! the internet alone, and let lead where it leads where the policy names it.

use lunarlight_egress::outward::{InwardError, addresses};
use lunarlight_egress::{Egress, Hosts, OneLabel, Outward, Policy};
use lunarlight_http::{Http, Request, UnansweredKind};
use lunarlight_testkit::{FakeResolver, ScriptedHttp, answered};

use crate::shared::{OUT_V4, answering, at, get, ip, moved, ok};

const DB: &str = "http://db:8080/x";

/// The address `db` stands for on a network of its own.
const NEAR: &str = "10.0.0.5";

const SAID: &str = "its host is a name of one label, which no host on the internet has";

fn naming(hosts: &[&str]) -> Policy {
    Policy::STANDARD.one_label(OneLabel::new(hosts).unwrap())
}

fn near() -> FakeResolver {
    FakeResolver::default().with("db", [ip(NEAR)])
}

#[test]
fn a_host_of_one_label_is_refused_before_anyone_is_asked() {
    let looked_up = Policy::STANDARD.special_use_looked_up();
    let unchecked = Policy::STANDARD.outward(Outward::NamesUnchecked);
    for policy in [Policy::STANDARD, looked_up, unchecked, naming(&["redis"])] {
        // It is refused for its name, wherever that leads.
        let resolver = FakeResolver::default().with("db", [ip(OUT_V4)]);
        let http = ScriptedHttp::default();
        let egress = Egress::new(&http, &resolver, policy);
        let held = Request {
            addresses: Some(vec![ip(OUT_V4)]),
            ..get(DB)
        };
        for request in [get(DB), held] {
            let refused = answered(egress.send(request)).unwrap().unwrap_err();
            assert_eq!(refused.unanswered(), UnansweredKind::Refused);
            assert_eq!(refused.reason(), SAID);
        }
        assert_eq!(resolver.asked(), Vec::<String>::new());
        assert_eq!(http.finish(), Ok(()));
    }
    assert_eq!(
        answered(addresses(&near(), "db")).unwrap(),
        Err(InwardError::OneLabel)
    );
}

/// A named host is the application's own, so it leads where it leads, and
/// the request is held to what its name stood for as every other is.
#[test]
fn a_named_host_of_one_label_leads_where_it_leads_and_is_held_there() {
    let http = answering([(DB, ok())]);
    let resolver = near();
    let egress = Egress::new(&http, &resolver, naming(&["db"]));
    assert_eq!(answered(egress.send(get(DB))).unwrap(), Ok(ok()));
    assert_eq!(resolver.asked(), ["db"]);
    let held: Vec<_> = http.sent().into_iter().map(|sent| sent.addresses).collect();
    assert_eq!(held, [Some(vec![ip(NEAR)])]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_named_localhost_is_this_machine_and_nobody_is_asked() {
    let url = "http://localhost:8080/";
    let http = answering([(url, ok())]);
    let resolver = FakeResolver::default().with("localhost", [ip(OUT_V4)]);
    let egress = Egress::new(&http, &resolver, naming(&["localhost"]));
    assert_eq!(answered(egress.send(get(url))).unwrap(), Ok(ok()));
    let held: Vec<_> = http.sent().into_iter().map(|sent| sent.addresses).collect();
    assert_eq!(held, [Some(vec![ip("127.0.0.1"), ip("::1")])]);
    assert_eq!(resolver.asked(), Vec::<String>::new());
    assert_eq!(http.finish(), Ok(()));
}

/// A named host that stands for nothing, or cannot be looked up, or is held
/// to no address, is reached no more than any other.
#[test]
fn a_named_host_that_leads_nowhere_is_not_reached() {
    let failing = FakeResolver::default().failing("db", "no answer");
    for (resolver, request, kind) in [
        (FakeResolver::default(), get(DB), UnansweredKind::Refused),
        (failing, get(DB), UnansweredKind::Unconnected),
        (
            near(),
            Request {
                addresses: Some(Vec::new()),
                ..get(DB)
            },
            UnansweredKind::Refused,
        ),
    ] {
        let http = ScriptedHttp::default();
        let egress = Egress::new(&http, resolver, naming(&["db"]));
        let refused = answered(egress.send(request)).unwrap().unwrap_err();
        assert_eq!(refused.unanswered(), kind, "{refused}");
        assert_eq!(http.finish(), Ok(()));
    }
}

/// Naming a host of one label lets that one lead inward and nothing else:
/// not a name beside it, not an address, not a name beneath it.
#[test]
fn naming_a_host_widens_nothing_beside_it() {
    for url in [
        "http://10.0.0.5/",
        "http://127.0.0.1/",
        "http://api.out-there/",
        "http://db.internal/",
        "http://app.localhost/",
        "http://redis/",
    ] {
        let http = ScriptedHttp::default();
        let resolver = at(&[NEAR]).with("redis", [ip(NEAR)]);
        let egress = Egress::new(&http, resolver, naming(&["db", "localhost"]));
        let refused = answered(egress.send(get(url))).unwrap().unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused, "{url}");
        assert_eq!(http.finish(), Ok(()));
    }
}

/// The rest of the policy holds for a named host: the list of hosts, and
/// this host's own addresses.
#[test]
fn a_named_host_is_held_to_the_rest_of_the_policy() {
    let listed = naming(&["db"]).only(Hosts::new(["api.out-there"]).unwrap());
    let own = naming(&["db"]).own([ip(NEAR)]);
    for (policy, said) in [
        (listed, "its host is not one the policy lists"),
        (own, "its host stands for an address of this host's own"),
    ] {
        let http = ScriptedHttp::default();
        let egress = Egress::new(&http, near(), policy);
        let refused = answered(egress.send(get(DB))).unwrap().unwrap_err();
        assert_eq!(refused.reason(), said);
        assert_eq!(http.finish(), Ok(()));
    }
}

/// A redirect inward by a name of one label is refused as the request itself
/// would be.
#[test]
fn a_redirect_to_a_host_of_one_label_is_refused() {
    let api = "https://api.out-there/x";
    let http = answering([(api, moved("https://db/x"))]);
    let policy = Policy {
        redirects: 1,
        ..Policy::STANDARD
    };
    let egress = Egress::new(&http, at(&[OUT_V4]).with("db", [ip(OUT_V4)]), policy);
    let refused = answered(egress.send(get(api))).unwrap().unwrap_err();
    assert_eq!(refused.reason(), SAID);
    assert_eq!(http.finish(), Ok(()));
}
