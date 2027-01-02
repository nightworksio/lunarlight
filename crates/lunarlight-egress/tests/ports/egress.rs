//! What is sent, and where it may lead.

use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use lunarlight_egress::{Egress, HostedError, Hosts, NoResolver, Outward, Pin, Policy};
use lunarlight_http::{Headers, Http, Method, Request, Response, UnansweredKind, UnconnectedKind};
use lunarlight_port::poll_once;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::{FakeResolver, ScriptedHttp, StoppedClock, StoppedTimer, answered};

use crate::shared::{OUT_V4, OUT_V6, answering, at, get, ip, moved, ok};

fn following(redirects: u8) -> Policy {
    Policy {
        redirects,
        ..Policy::STANDARD
    }
}

/// The `GET` of `url` as the standard policy sends it on: reading what
/// the policy lets it, since it asks for no ceiling of its own, and with
/// the whole of its `connect` left, as a lookup on a clock that stands
/// still takes none of it.
fn sent(url: &str) -> Request {
    Request {
        connect: Some(Policy::STANDARD.connect.get()),
        ..unheld(url)
    }
}

/// The `GET` of `url` as the standard policy sends it on held to no
/// address: its client looks its name up within its own `connect`, so
/// none is handed on with it.
fn unheld(url: &str) -> Request {
    get(url).at_most(Policy::BODY)
}

#[test]
fn a_request_is_sent_held_to_the_addresses_it_was_checked_for() {
    let http = answering([("https://api.out-there/x", ok())]);
    let egress = Egress::new(&http, at(&[OUT_V4]), Policy::STANDARD);
    let answer = answered(egress.send(get("https://api.out-there/x"))).unwrap();
    assert_eq!(answer, Ok(ok()));
    assert_eq!(
        http.sent(),
        [Request {
            addresses: Some(vec![ip(OUT_V4)]),
            ..sent("https://api.out-there/x")
        }]
    );
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_client_says_which_policy_it_is_held_to() {
    let egress = Egress::new((), NoResolver, following(3));
    assert_eq!(egress.policy(), &following(3));
}

#[test]
fn a_request_that_leads_inward_is_refused_unsent_and_the_address_is_not_named() {
    let http = ScriptedHttp::default();
    let egress = Egress::new(&http, at(&["10.0.0.5"]), Policy::STANDARD);
    let refused = answered(egress.send(get("https://api.out-there/x")))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(
        refused.to_string(),
        "https://api.out-there/x may not be reached: \
         its host stands for an address that is not on the internet"
    );
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_name_that_cannot_be_looked_up_may_be_asked_again() {
    let http = ScriptedHttp::default();
    let resolver = FakeResolver::default().failing("api.out-there", "no answer");
    let egress = Egress::new(&http, resolver, Policy::STANDARD);
    let failed = answered(egress.send(get("https://api.out-there/x")))
        .unwrap()
        .unwrap_err();
    assert_eq!(failed.unanswered(), UnansweredKind::Unconnected);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_request_reads_no_more_than_the_policy_and_no_more_than_it_asked() {
    let policy = Policy {
        body_most: 4,
        ..Policy::STANDARD
    };
    let url = "https://api.out-there/";
    let http = answering([(url, ok()), (url, ok())]);
    let egress = Egress::new(&http, at(&[OUT_V4]), policy);
    answered(egress.send(get(url))).unwrap().unwrap();
    answered(egress.send(get(url).at_most(2))).unwrap().unwrap();
    let most: Vec<usize> = http.sent().iter().map(Request::reads).collect();
    assert_eq!(most, [4, 2]);
    assert_eq!(http.finish(), Ok(()));
}

/// A request that asks for no ceiling of its own reads what the policy
/// lets it, more than a request reads where nothing says or less, so a
/// caller sets its limit once, on the policy; one that asks for a ceiling
/// keeps it where the policy allows more.
#[test]
fn a_request_that_asks_no_ceiling_reads_what_the_policy_lets_it() {
    let url = "https://api.out-there/";
    for body_most in [Policy::MOST_BODY_BYTES, 4] {
        let policy = Policy {
            body_most,
            ..Policy::STANDARD
        };
        let http = answering([(url, ok()), (url, ok())]);
        let egress = Egress::new(&http, at(&[OUT_V4]), policy);
        answered(egress.send(get(url))).unwrap().unwrap();
        answered(egress.send(get(url).at_most(2))).unwrap().unwrap();
        let most: Vec<Option<usize>> = http.sent().iter().map(|sent| sent.most).collect();
        assert_eq!(most, [Some(body_most), Some(body_most.min(2))]);
        assert_eq!(http.finish(), Ok(()));
    }
    const { assert!(Policy::MOST_BODY_BYTES > Request::MOST) };
}

/// A body longer than the policy reads is told by the policy's limit, the
/// one that held, and not by the larger one the request asked for, so
/// whoever reads the refusal knows which limit to raise.
#[test]
fn a_body_too_long_for_the_policy_names_the_policy_s_limit() {
    let policy = Policy {
        body_most: 4,
        ..Policy::STANDARD
    };
    let url = "https://api.out-there/";
    let long = Response::new(200, Headers::new(), "done, and more");
    let http = answering([(url, long)]);
    let egress = Egress::new(&http, at(&[OUT_V4]), policy);
    let answer = answered(egress.send(get(url).at_most(1024)))
        .unwrap()
        .unwrap();
    assert_eq!((answer.body.as_deref(), answer.most), (None, 4));
    assert_eq!(answer.too_long().and_then(|long| long.most()), Some(4));
    assert_eq!(http.finish(), Ok(()));
}

/// Where internal addresses are allowed nothing is looked up, and a URL is
/// still read the one way.
#[test]
fn an_internal_address_is_reached_where_the_policy_says_so() {
    let (address, name) = ("http://127.0.0.1:8080/x", "http://media:8096/x");
    let http = answering([(address, ok()), (name, ok())]);
    let resolver = FakeResolver::default();
    let egress = Egress::new(
        &http,
        &resolver,
        Policy::STANDARD.outward(Outward::InternalAllowed),
    );
    answered(egress.send(get("http://127.1:8080/x")))
        .unwrap()
        .unwrap();
    answered(egress.send(get(name))).unwrap().unwrap();
    for url in ["file:///etc/passwd", "http://ana:word@media/"] {
        let refused = answered(egress.send(get(url))).unwrap().unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused, "{url}");
    }
    assert_eq!(http.sent(), [unheld(address), unheld(name)]);
    assert_eq!(resolver.asked(), Vec::<String>::new());
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_redirect_is_answered_and_not_followed_unless_the_policy_says_so() {
    let (url, answer) = ("https://api.out-there/", moved("https://cdn.out-there/"));
    let http = answering([(url, answer.clone())]);
    let egress = Egress::new(&http, at(&[OUT_V4]), Policy::STANDARD);
    assert_eq!(answered(egress.send(get(url))).unwrap(), Ok(answer));
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn each_host_a_request_is_redirected_to_is_checked_for_itself() {
    let (first, second) = ("https://api.out-there/", "https://cdn.out-there/c");
    let http = answering([(first, moved(second)), (second, ok())]);
    let resolver = at(&[OUT_V4]).with("cdn.out-there", [ip(OUT_V6)]);
    let egress = Egress::new(&http, &resolver, following(2));
    assert_eq!(answered(egress.send(get(first))).unwrap(), Ok(ok()));
    assert_eq!(resolver.asked(), ["api.out-there", "cdn.out-there"]);
    let held: Vec<_> = http.sent().into_iter().map(|sent| sent.addresses).collect();
    assert_eq!(held, [Some(vec![ip(OUT_V4)]), Some(vec![ip(OUT_V6)])]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_redirect_inward_is_refused_and_says_where_it_led() {
    let url = "https://api.out-there/";
    for (location, said) in [
        (
            "https://169.254.169.254/latest/meta-data",
            "https://169.254.169.254[REDACTED]",
        ),
        ("https://0xa9fea9fe/", "https://169.254.169.254[REDACTED]"),
        ("https://[::1]/", "https://[::1][REDACTED]"),
        (
            "https://cdn.out-there/c?key=x",
            "https://cdn.out-there[REDACTED]",
        ),
    ] {
        let http = answering([(url, moved(location))]);
        let resolver = at(&[OUT_V4]).with("cdn.out-there", [ip("10.0.0.5")]);
        let egress = Egress::new(&http, resolver, following(2));
        let refused = answered(egress.send(get(url))).unwrap().unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused, "{location}");
        assert_eq!(refused.url(), said);
        assert_eq!(http.finish(), Ok(()), "{location}");
    }
}

#[test]
fn no_more_redirects_are_followed_than_the_policy_says() {
    let last = moved("/3");
    let http = answering([
        ("https://api.out-there/", moved("/1")),
        ("https://api.out-there/1", moved("/2")),
        ("https://api.out-there/2", last.clone()),
    ]);
    let egress = Egress::new(&http, at(&[OUT_V4]), following(2));
    assert_eq!(
        answered(egress.send(get("https://api.out-there/"))).unwrap(),
        Ok(last)
    );
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_request_held_to_addresses_or_to_a_pin_is_not_redirected() {
    let (url, answer) = ("https://api.out-there/", moved("https://cdn.out-there/"));
    let held = Request {
        addresses: Some(vec![ip(OUT_V4)]),
        ..get(url)
    };
    let pinned = Policy {
        pins: Some(vec![Pin::new([0; 32])]),
        ..following(2)
    };
    for (policy, request) in [(following(2), held), (pinned, get(url))] {
        let http = answering([(url, answer.clone())]);
        let egress = Egress::new(&http, at(&[OUT_V4]), policy);
        assert_eq!(answered(egress.send(request)).unwrap(), Ok(answer.clone()));
        assert_eq!(http.finish(), Ok(()));
    }
}

/// A client that can be held to addresses is not led inward by them because
/// names are left unchecked.
#[test]
fn addresses_a_request_is_held_to_are_judged_where_names_are_not() {
    let http = answering([("https://api.out-there/", ok())]);
    let resolver = FakeResolver::default();
    let egress = Egress::new(
        &http,
        &resolver,
        Policy::STANDARD.outward(Outward::NamesUnchecked),
    );
    let held = |address| Request {
        addresses: Some(vec![ip(address)]),
        ..get("https://api.out-there/")
    };
    assert_eq!(answered(egress.send(held(OUT_V4))).unwrap(), Ok(ok()));
    let refused = answered(egress.send(held("10.0.0.5")))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(http.finish(), Ok(()));
    assert_eq!(resolver.asked(), Vec::<String>::new());
}

/// A redirect leads to another host, whose spelling is judged as the first
/// one's was.
#[test]
fn a_redirect_is_judged_as_written_where_names_are_unchecked() {
    let (first, second) = ("https://api.out-there/", "https://cdn.out-there/");
    let http = answering([(first, moved(second)), (second, moved("https://127.1/"))]);
    let egress = Egress::hosted(&http, following(2).outward(Outward::NamesUnchecked)).unwrap();
    let refused = answered(egress.send(get(first))).unwrap().unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    let held = http.sent().into_iter().map(|sent| sent.addresses);
    assert_eq!(held.collect::<Vec<_>>(), [None, None]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_name_is_sent_to_unheld_and_an_internal_address_is_not() {
    let url = "https://api.out-there/x";
    let http = answering([(url, ok())]);
    let egress = Egress::hosted(&http, Policy::STANDARD.outward(Outward::NamesUnchecked)).unwrap();
    answered(egress.send(get(url))).unwrap().unwrap();
    for url in ["http://127.1/", "http://localhost:8080/"] {
        let refused = answered(egress.send(get(url))).unwrap().unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused, "{url}");
    }
    assert_eq!(http.sent(), [unheld(url)]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn where_names_are_checked_and_there_is_no_resolver_every_name_is_refused() {
    let http = ScriptedHttp::default();
    let egress = Egress::new(&http, NoResolver, Policy::STANDARD);
    let refused = answered(egress.send(get("https://api.out-there/")))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(http.finish(), Ok(()));
}

fn listing(hosts: &[&str], redirects: u8) -> Policy {
    following(redirects).only(Hosts::new(hosts).unwrap())
}

#[test]
fn a_host_that_is_not_listed_is_refused_unsent_named_and_never_looked_up() {
    let http = answering([("https://api.out-there/x", ok())]);
    let resolver = at(&[OUT_V4]).with("cdn.out-there", [ip(OUT_V6)]);
    let egress = Egress::new(&http, &resolver, listing(&["api.out-there"], 0));
    assert_eq!(
        answered(egress.send(get("https://api.out-there/x"))).unwrap(),
        Ok(ok())
    );
    let refused = answered(egress.send(get("https://cdn.out-there/x")))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(
        refused.to_string(),
        "https://cdn.out-there/x may not be reached: its host is not one the policy lists"
    );
    assert_eq!(resolver.asked(), ["api.out-there"]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn each_host_a_request_is_redirected_to_has_to_be_listed() {
    let (first, second) = ("https://api.out-there/", "https://cdn.out-there/c");
    let resolver = at(&[OUT_V4]).with("cdn.out-there", [ip(OUT_V6)]);

    let http = answering([(first, moved(second)), (second, ok())]);
    let both = listing(&["api.out-there", "cdn.out-there"], 2);
    let egress = Egress::new(&http, &resolver, both);
    assert_eq!(answered(egress.send(get(first))).unwrap(), Ok(ok()));
    assert_eq!(http.finish(), Ok(()));

    let http = answering([(first, moved(second))]);
    let egress = Egress::new(&http, &resolver, listing(&["api.out-there"], 2));
    let refused = answered(egress.send(get(first))).unwrap().unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(
        refused.to_string(),
        "https://cdn.out-there[REDACTED] may not be reached: its host is not one the policy lists"
    );
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_listed_host_that_leads_inward_is_still_refused() {
    let http = ScriptedHttp::default();
    let egress = Egress::new(&http, at(&["10.0.0.5"]), listing(&["api.out-there"], 0));
    let refused = answered(egress.send(get("https://api.out-there/")))
        .unwrap()
        .unwrap_err();
    assert_eq!(
        refused.reason(),
        "its host stands for an address that is not on the internet"
    );
    let egress = Egress::new(&http, NoResolver, listing(&["127.0.0.1"], 0));
    let refused = answered(egress.send(get("http://127.1/")))
        .unwrap()
        .unwrap_err();
    assert_eq!(
        refused.reason(),
        "its host stands for an address that is not on the internet"
    );
    assert_eq!(http.finish(), Ok(()));
}

/// The list holds wherever the client is, the hosts that look names up
/// themselves included, and whatever the request is already held to.
#[test]
fn the_list_holds_where_names_are_unchecked_internal_allowed_or_addresses_held() {
    let url = "https://cdn.out-there/";
    let held = Request {
        addresses: Some(vec![ip(OUT_V4)]),
        ..get(url)
    };
    let listed = listing(&["api.out-there"], 0);
    let unlisted = "its host is not one the policy lists";
    let http = ScriptedHttp::default();
    for (policy, request, said) in [
        (
            listed.clone().outward(Outward::NamesUnchecked),
            get(url),
            unlisted,
        ),
        (
            listed.clone().outward(Outward::InternalAllowed),
            get(url),
            unlisted,
        ),
        (listed.clone(), held, unlisted),
        (
            listed.clone(),
            get("ftp://api.out-there/"),
            "it is not a web address with a host",
        ),
    ] {
        let egress = Egress::new(&http, FakeResolver::default(), policy);
        let refused = answered(egress.send(request)).unwrap().unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused);
        assert_eq!(refused.reason(), said);
    }
    let egress = Egress::hosted(&http, listed.outward(Outward::NamesUnchecked)).unwrap();
    let refused = answered(egress.send(get(url))).unwrap().unwrap_err();
    assert_eq!(refused.reason(), unlisted);
    assert_eq!(http.finish(), Ok(()));
}

/// A caller who held all of a URL as a secret held its host as one too.
#[test]
fn a_host_held_as_a_secret_is_not_named_by_its_refusal() {
    let http = ScriptedHttp::default();
    let egress = Egress::new(
        &http,
        FakeResolver::default(),
        listing(&["api.out-there"], 0),
    );
    let url = SecretText::secret(Secret::new("https://hidden.out-there/x".to_owned()));
    let refused = answered(egress.send(Request::new(Method::Get, url)))
        .unwrap()
        .unwrap_err();
    assert_eq!(
        refused.to_string(),
        "[REDACTED] may not be reached: its host is not one the policy lists"
    );
    assert_eq!(http.finish(), Ok(()));
}

/// A special-use name is refused before the resolver is asked, by default
/// and wherever names go unchecked, and looked up where the policy says so or
/// allows internal addresses.
#[test]
fn a_special_use_name_is_refused_unasked_unless_the_policy_looks_it_up() {
    let unchecked = Policy::STANDARD.outward(Outward::NamesUnchecked);
    for url in [
        "https://api.example/x",
        "https://printer.local/x",
        "https://db.internal/x",
        "https://nas.lan/x",
        "https://LOCALHOST./x",
        "http://localhost:8080/",
    ] {
        for policy in [
            Policy::STANDARD,
            unchecked.clone(),
            unchecked.clone().special_use_looked_up(),
        ] {
            let http = ScriptedHttp::default();
            let resolver = FakeResolver::default();
            let egress = Egress::new(&http, &resolver, policy);
            let refused = answered(egress.send(get(url))).unwrap().unwrap_err();
            assert_eq!(refused.unanswered(), UnansweredKind::Refused, "{url}");
            assert!(
                refused.to_string().ends_with(
                    "its host is a special-use name, which leads nowhere on the internet"
                ),
                "{url}: {refused}"
            );
            assert_eq!(resolver.asked(), Vec::<String>::new());
            assert_eq!(http.finish(), Ok(()));
        }
    }
    let http = answering([("https://example.com/x", ok())]);
    let resolver = FakeResolver::default().with("example.com", [ip(OUT_V4)]);
    let egress = Egress::new(&http, &resolver, Policy::STANDARD.special_use_looked_up());
    assert_eq!(
        answered(egress.send(get("https://example.com/x"))).unwrap(),
        Ok(ok())
    );
    assert_eq!(resolver.asked(), ["example.com"]);
    let http = answering([("https://db.internal/x", ok())]);
    let egress = Egress::new(
        &http,
        NoResolver,
        Policy::STANDARD.outward(Outward::InternalAllowed),
    );
    assert_eq!(
        answered(egress.send(get("https://db.internal/x"))).unwrap(),
        Ok(ok())
    );
}

/// `localhost` and the names beneath it are this machine's address wherever
/// a special-use name is looked up: nobody is asked, and nothing is sent.
#[test]
fn the_names_of_this_machine_are_refused_unasked_where_special_use_names_are_looked_up() {
    for url in [
        "http://localhost:8080/",
        "https://LOCALHOST./x",
        "https://app.localhost/x",
    ] {
        let http = ScriptedHttp::default();
        let resolver = FakeResolver::default().with("localhost", [ip(OUT_V4)]);
        let egress = Egress::new(&http, &resolver, Policy::STANDARD.special_use_looked_up());
        let refused = answered(egress.send(get(url))).unwrap().unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused, "{url}");
        assert!(
            refused
                .to_string()
                .ends_with("its host stands for an address that is not on the internet"),
            "{url}: {refused}"
        );
        let held = Request {
            addresses: Some(vec![ip(OUT_V4)]),
            ..get(url)
        };
        let refused = answered(egress.send(held)).unwrap().unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused, "{url}");
        assert_eq!(resolver.asked(), Vec::<String>::new());
        assert_eq!(http.finish(), Ok(()));
    }
}

/// Where names go unchecked nothing is looked up, so a host that connects by
/// itself refuses a policy that would have special-use names looked up.
#[test]
fn a_hosted_client_refuses_to_look_special_use_names_up_where_names_go_unchecked() {
    let looked_up = Policy::STANDARD.special_use_looked_up();
    let refused = Egress::hosted((), looked_up.clone().outward(Outward::NamesUnchecked)).err();
    assert_eq!(refused, Some(HostedError::SpecialUse));
    assert!(Egress::hosted((), looked_up.outward(Outward::InternalAllowed)).is_ok());
}

/// A name written with more than its root's one dot: no DNS name has an empty
/// label, and each of these, read as a URL parser reads it, ends in two dots
/// or more. A resolver may read one as the name without them.
const PAST_THE_ROOT: [&str; 11] = [
    "http://localhost../",
    "http://LOCALHOST..:8080/x",
    "http://localhost.%2e/",
    "http://localhost%2e%2e/",
    "http://localhost\u{3002}\u{3002}/",
    "http://localhost.../",
    "http://a.localhost../",
    "http://printer.local../",
    "http://db.internal../",
    "http://nas.lan../",
    "http://api.out-there../",
];

/// A name with an empty label anywhere else.
const HOLLOW: [&str; 3] = [
    "http://.localhost/",
    "http://a..localhost/",
    "http://api..out-there/",
];

/// Every way a policy may leave names and special-use names.
fn every_policy() -> [Policy; 6] {
    let looked_up = Policy::STANDARD.special_use_looked_up();
    let unchecked = Policy::STANDARD.outward(Outward::NamesUnchecked);
    [
        Policy::STANDARD,
        looked_up.clone(),
        unchecked.clone(),
        unchecked.special_use_looked_up(),
        looked_up.outward(Outward::NamesUnchecked),
        Policy::STANDARD.outward(Outward::InternalAllowed),
    ]
}

/// What a resolver may say of a name: nothing, every spelling of it out on
/// the internet, or that it cannot say.
fn every_resolver(url: &str) -> [FakeResolver; 3] {
    let names = [
        "localhost..",
        "localhost...",
        "localhost.",
        "localhost",
        "a.localhost..",
        "printer.local..",
        "db.internal..",
        "nas.lan..",
        "api.out-there..",
        ".localhost",
        "a..localhost",
        "api..out-there",
    ];
    let answering = names
        .iter()
        .fold(FakeResolver::default(), |resolver, name| {
            resolver.with(name, [ip(OUT_V4)])
        });
    let failing = names
        .iter()
        .fold(FakeResolver::default(), |resolver, name| {
            resolver.failing(name, url)
        });
    [FakeResolver::default(), answering, failing]
}

/// A host with an empty label names no host: under every policy, whatever a
/// resolver would say and whether or not the request is held to addresses,
/// it is refused, nothing is asked and nothing is sent.
#[test]
fn a_name_with_an_empty_label_is_refused_under_every_policy_unasked_and_unsent() {
    for url in PAST_THE_ROOT.iter().chain(&HOLLOW) {
        for policy in every_policy() {
            for resolver in every_resolver(url) {
                for addresses in [None, Some(vec![ip(OUT_V4)])] {
                    let http = ScriptedHttp::default();
                    let egress = Egress::new(&http, &resolver, policy.clone());
                    let request = Request {
                        addresses: addresses.clone(),
                        ..get(url)
                    };
                    let said = format!("{url} {policy:?} {addresses:?}");
                    let refused = answered(egress.send(request)).unwrap().unwrap_err();
                    assert_eq!(refused.unanswered(), UnansweredKind::Refused, "{said}");
                    assert!(
                        refused
                            .to_string()
                            .ends_with("it is not a web address with a host"),
                        "{said}: {refused}"
                    );
                    assert_eq!(resolver.asked(), Vec::<String>::new(), "{said}");
                    assert_eq!(http.finish(), Ok(()), "{said}");
                }
            }
        }
    }
}

/// A name a policy that leaves names unchecked would send unheld is refused
/// there too when the request comes held to addresses: a special-use name is
/// refused as written, whatever the policy says of looking one up.
#[test]
fn a_special_use_name_held_to_addresses_is_refused_where_names_go_unchecked() {
    let looked_up = Policy::STANDARD.special_use_looked_up();
    for policy in [
        looked_up.clone().outward(Outward::NamesUnchecked),
        Policy::STANDARD
            .outward(Outward::NamesUnchecked)
            .special_use_looked_up(),
    ] {
        for url in [
            "https://printer.local./x",
            "https://example.com/x",
            "https://nas.lan/x",
        ] {
            let http = ScriptedHttp::default();
            let resolver = FakeResolver::default();
            let egress = Egress::new(&http, &resolver, policy.clone());
            let held = Request {
                addresses: Some(vec![ip(OUT_V4)]),
                ..get(url)
            };
            let refused = answered(egress.send(held)).unwrap().unwrap_err();
            assert!(
                refused.to_string().ends_with(
                    "its host is a special-use name, which leads nowhere on the internet"
                ),
                "{url}: {refused}"
            );
            assert_eq!(resolver.asked(), Vec::<String>::new());
            assert_eq!(http.finish(), Ok(()));
        }
    }
}

#[test]
fn a_request_to_the_hosts_own_address_is_refused_unsent_on_every_hop() {
    let http = ScriptedHttp::default();
    let own = Policy::STANDARD.own([ip(OUT_V4)]);
    let egress = Egress::new(&http, at(&[OUT_V4]), own.clone());
    let refused = answered(egress.send(get("https://api.out-there/x")))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(
        refused.to_string(),
        "https://api.out-there/x may not be reached: \
         its host stands for an address of this host's own"
    );
    let anywhere = Egress::new(
        &http,
        FakeResolver::default(),
        own.clone().outward(Outward::InternalAllowed),
    );
    let refused = answered(anywhere.send(get("https://192.88.99.10/x")))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(http.finish(), Ok(()));

    let http = answering([("https://api.out-there/x", moved("https://192.88.99.10/"))]);
    let following = Policy {
        redirects: 1,
        ..own
    };
    let egress = Egress::new(&http, at(&[OUT_V6]), following);
    let refused = answered(egress.send(get("https://api.out-there/x")))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(http.finish(), Ok(()));
}

const OUT_THERE: &str = "https://api.out-there/x";

/// A resolver on `clock` that times what it is asked to, and where
/// `api.out-there` stands for an address once `after` seconds have passed.
fn looked_up_after(clock: &StoppedClock, after: u64) -> FakeResolver {
    let timer = StoppedTimer::new(clock);
    FakeResolver::default()
        .late(
            "api.out-there",
            [ip(OUT_V4)],
            Duration::from_secs(after),
            &timer,
        )
        .timing(&timer)
}

#[test]
fn a_request_s_connection_is_left_what_its_lookup_did_not_take() {
    let clock = StoppedClock::default();
    let resolver = looked_up_after(&clock, 6);
    let http = answering([(OUT_THERE, ok())]);
    let egress = Egress::new(&http, &resolver, Policy::STANDARD);
    let mut sending = pin!(egress.send(get(OUT_THERE)));
    assert!(poll_once(sending.as_mut()).is_pending());
    clock.advance(Duration::from_secs(6));
    assert_eq!(poll_once(sending.as_mut()), Poll::Ready(Ok(ok())));
    assert_eq!(
        http.sent(),
        [Request {
            addresses: Some(vec![ip(OUT_V4)]),
            connect: Some(Duration::from_secs(4)),
            ..sent(OUT_THERE)
        }]
    );
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_lookup_that_takes_the_whole_connect_sends_nothing() {
    let late = |clock: &StoppedClock| looked_up_after(clock, 10);
    let silent = |clock: &StoppedClock| {
        FakeResolver::default()
            .silent("api.out-there")
            .timing(&StoppedTimer::new(clock))
    };
    for resolver in [late as fn(&StoppedClock) -> FakeResolver, silent] {
        let clock = StoppedClock::default();
        let resolver = resolver(&clock);
        let http = ScriptedHttp::default();
        let egress = Egress::new(&http, &resolver, Policy::STANDARD);
        let mut sending = pin!(egress.send(get(OUT_THERE)));
        assert!(poll_once(sending.as_mut()).is_pending());
        clock.advance(Duration::from_secs(9));
        assert!(poll_once(sending.as_mut()).is_pending());
        clock.advance(Duration::from_secs(1));
        let Poll::Ready(Err(passed)) = poll_once(sending.as_mut()) else {
            panic!("the request is still waiting after the policy's connect");
        };
        assert_eq!(passed.unconnected(), Some(UnconnectedKind::TimedOut));
        assert_eq!(passed.reason(), Policy::CONNECT_PASSED);
        assert_eq!(http.sent(), Vec::<Request>::new());
        assert_eq!(http.finish(), Ok(()));
    }
}

/// `request` sent through `egress` on `clock`, its lookups let pass as
/// each of `waits` passes in turn, and what it came to.
fn sent_over<H: Http>(
    egress: &Egress<H, &FakeResolver>,
    request: Request,
    clock: &StoppedClock,
    waits: &[u64],
) -> Result<Response, lunarlight_http::HttpError> {
    let mut sending = pin!(egress.send(request));
    for wait in waits {
        assert!(poll_once(sending.as_mut()).is_pending());
        clock.advance(Duration::from_secs(*wait));
    }
    let Poll::Ready(done) = poll_once(sending.as_mut()) else {
        panic!("the request is still waiting after every lookup was answered");
    };
    done
}

#[test]
fn a_caller_s_connect_holds_where_it_is_shorter_than_what_is_left() {
    // Asked for 3 s, and 4 s left: 3. Asked for 5 s, and 4 s left: 4.
    for (asked, given) in [(3, 3), (5, 4)] {
        let clock = StoppedClock::default();
        let resolver = looked_up_after(&clock, 6);
        let http = answering([(OUT_THERE, ok())]);
        let egress = Egress::new(&http, &resolver, Policy::STANDARD);
        let asked = Request {
            connect: Some(Duration::from_secs(asked)),
            ..get(OUT_THERE)
        };
        assert_eq!(sent_over(&egress, asked, &clock, &[6]), Ok(ok()));
        let connects: Vec<_> = http.sent().into_iter().map(|sent| sent.connect).collect();
        assert_eq!(connects, [Some(Duration::from_secs(given))]);
        assert_eq!(http.finish(), Ok(()));
    }
}

#[test]
fn a_request_given_no_time_to_open_in_is_not_sent() {
    let http = ScriptedHttp::default();
    let egress = Egress::new(&http, at(&[OUT_V4]), Policy::STANDARD);
    let none = Request {
        connect: Some(Duration::ZERO),
        ..get(OUT_THERE)
    };
    let passed = answered(egress.send(none)).unwrap().unwrap_err();
    assert_eq!(passed.unconnected(), Some(UnconnectedKind::TimedOut));
    assert_eq!(passed.reason(), Policy::CONNECT_PASSED);
    assert_eq!(http.sent(), Vec::<Request>::new());
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn each_hop_is_given_the_callers_time_and_not_what_the_hop_before_left() {
    const CDN: &str = "https://cdn.out-there/c";
    // Without a time of the caller's, each hop has the policy's whole
    // connect less its own lookup; with one, the caller's where shorter.
    for (asked, given) in [(None, [4, 9]), (Some(5), [4, 5])] {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let resolver = looked_up_after(&clock, 6).late(
            "cdn.out-there",
            [ip(OUT_V6)],
            Duration::from_secs(1),
            &timer,
        );
        let http = answering([(OUT_THERE, moved(CDN)), (CDN, ok())]);
        let egress = Egress::new(&http, &resolver, following(1));
        let request = Request {
            connect: asked.map(Duration::from_secs),
            ..get(OUT_THERE)
        };
        assert_eq!(sent_over(&egress, request, &clock, &[6, 1]), Ok(ok()));
        let connects: Vec<_> = http.sent().into_iter().map(|sent| sent.connect).collect();
        assert_eq!(
            connects,
            given.map(|given| Some(Duration::from_secs(given)))
        );
        assert_eq!(http.finish(), Ok(()));
    }
}

#[test]
fn an_unheld_request_carries_the_caller_s_connect_alone() {
    let url = "http://media:8096/x";
    let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
    let asked = |connect: Option<u64>| Request {
        connect: connect.map(Duration::from_secs),
        ..get(url)
    };
    // None of its own, none handed on; one of its own, at most the policy's.
    for (connect, carried) in [(None, None), (Some(3), Some(3)), (Some(60), Some(10))] {
        let http = answering([(url, ok())]);
        let egress = Egress::new(&http, FakeResolver::default(), policy.clone());
        answered(egress.send(asked(connect))).unwrap().unwrap();
        let carried = Request {
            connect: carried.map(Duration::from_secs),
            ..unheld(url)
        };
        assert_eq!(http.sent(), [carried]);
        assert_eq!(http.finish(), Ok(()));
    }
    let http = ScriptedHttp::default();
    let egress = Egress::new(&http, FakeResolver::default(), policy);
    let passed = answered(egress.send(asked(Some(0)))).unwrap().unwrap_err();
    assert_eq!(passed.unconnected(), Some(UnconnectedKind::TimedOut));
    assert_eq!(http.sent(), Vec::<Request>::new());
    assert_eq!(http.finish(), Ok(()));
}

/// A resolver whose clock moves a millisecond each time it is read, as a
/// machine's own clock moves while a request is judged, and which stands
/// every name for `OUT_V4` at once.
#[derive(Default)]
struct Ticking(std::sync::atomic::AtomicI64);

impl lunarlight_egress::Clock for Ticking {
    fn now(&self) -> lunarlight_clock::Timestamp {
        let read = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        lunarlight_clock::Timestamp::from_millisecond(read).unwrap()
    }
}

impl lunarlight_egress::Timer for Ticking {
    fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
        std::future::pending()
    }
}

impl lunarlight_egress::Resolver for Ticking {
    fn addresses(
        &self,
        _host: &str,
    ) -> impl Future<Output = Result<Vec<std::net::IpAddr>, lunarlight_egress::ResolverError>> + Send
    {
        std::future::ready(Ok(vec![ip(OUT_V4)]))
    }
}

#[test]
fn time_that_passes_as_a_request_is_judged_is_spent_only_where_its_name_was_looked_up() {
    let whole = Policy::STANDARD.connect.get();
    let asking = Request {
        connect: Some(whole),
        ..get(OUT_THERE)
    };
    // Held to no address: the caller's, all of it.
    let http = answering([(OUT_THERE, ok())]);
    let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
    let egress = Egress::new(&http, Ticking::default(), policy);
    answered(egress.send(asking.clone())).unwrap().unwrap();
    let connects: Vec<_> = http.sent().into_iter().map(|sent| sent.connect).collect();
    assert_eq!(connects, [Some(whole)]);
    assert_eq!(http.finish(), Ok(()));
    // Looked up: what the clock moved by is spent.
    let http = answering([(OUT_THERE, ok())]);
    let egress = Egress::new(&http, Ticking::default(), Policy::STANDARD);
    answered(egress.send(asking)).unwrap().unwrap();
    let connects: Vec<_> = http.sent().into_iter().map(|sent| sent.connect).collect();
    assert_eq!(connects, [whole.checked_sub(Duration::from_millis(1))]);
    assert_eq!(http.finish(), Ok(()));
}
