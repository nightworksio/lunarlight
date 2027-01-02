//! A tunnel asked for with `CONNECT`, judged by the policy as a dial is.

use lunarlight_egress::outward::InwardError;
use lunarlight_egress::{Admits, Egress, Hosts, Outward, Policy, Tunnel, TunnelError, Tunnels};
use lunarlight_socket::{Dial, Dialer as _};
use lunarlight_testkit::{FakeResolver, ScriptedDialer, ScriptedStream, answered};

use crate::shared::{OUT_V4, OUT_V6, at, ip};

/// A request for a tunnel to `target`, as a client writes one.
fn asked(target: &str) -> Tunnel {
    let head = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n");
    Tunnels::https(Admits::Anyone)
        .read(head.as_bytes())
        .unwrap()
        .unwrap()
}

/// What `policy` makes of the tunnel to `target`, with names looked up
/// through `resolver`.
fn judged(policy: Policy, resolver: &FakeResolver, target: &str) -> Result<Tunnel, TunnelError> {
    answered(Egress::new((), resolver, policy).tunnelling(asked(target))).unwrap()
}

/// The addresses written, read.
fn addresses(written: &[&str]) -> Vec<std::net::IpAddr> {
    written.iter().map(|one| ip(one)).collect()
}

#[test]
fn a_tunnel_is_held_to_the_addresses_its_host_was_checked_against() {
    let resolver = at(&[OUT_V4, OUT_V6]);
    let tunnel = judged(Policy::STANDARD, &resolver, "api.out-there:443").unwrap();
    assert_eq!(tunnel.dial().addresses, Some(addresses(&[OUT_V4, OUT_V6])));
    assert_eq!(tunnel.dial().host(), "api.out-there");
    assert_eq!(tunnel.dial().port(), 443);
    assert_eq!(tunnel.head(), asked("api.out-there:443").head());
    assert_eq!(tunnel.headers(), asked("api.out-there:443").headers());
    assert_eq!(resolver.asked(), ["api.out-there"], "asked once");
}

#[test]
fn a_tunnel_to_a_host_that_stands_for_an_internal_address_is_refused() {
    for answer in [
        &["10.0.0.7"][..],
        &[OUT_V4, "10.0.0.7"],
        &["::ffff:127.0.0.1"],
    ] {
        let refused = judged(Policy::STANDARD, &at(answer), "api.out-there:443").unwrap_err();
        assert!(
            matches!(refused, TunnelError::Inward(InwardError::Internal(_))),
            "{answer:?}"
        );
        assert_eq!(refused.status(), 403);
    }
    let literal = judged(Policy::STANDARD, &FakeResolver::default(), "127.0.0.1:443");
    assert_eq!(literal.unwrap_err().kind(), "internal");
    let mapped = judged(
        Policy::STANDARD,
        &FakeResolver::default(),
        "[::ffff:10.0.0.7]:443",
    );
    assert_eq!(mapped.unwrap_err().kind(), "internal");
}

#[test]
fn a_tunnel_is_judged_by_every_rule_a_dial_is() {
    let resolver = at(&[OUT_V4]);
    let local = judged(Policy::STANDARD, &resolver, "printer.local:443");
    assert_eq!(
        local.unwrap_err(),
        TunnelError::Inward(InwardError::SpecialUse("local"))
    );
    let listed = Policy::STANDARD.only(Hosts::new(["other.out-there"]).unwrap());
    let unlisted = judged(listed, &resolver, "api.out-there:443").unwrap_err();
    assert_eq!(unlisted.kind(), "unlisted");
    assert_eq!(unlisted.status(), 403);
    assert_eq!(resolver.asked(), Vec::<String>::new(), "nobody was asked");
    let unresolved = FakeResolver::default().failing("api.out-there", "no answer");
    let failed = judged(Policy::STANDARD, &unresolved, "api.out-there:443").unwrap_err();
    assert_eq!((failed.kind(), failed.status()), ("unresolved", 403));
    let nowhere = judged(
        Policy::STANDARD,
        &FakeResolver::default(),
        "api.out-there:443",
    );
    let nowhere = nowhere.unwrap_err();
    assert_eq!((nowhere.kind(), nowhere.status()), ("nowhere", 403));
}

#[test]
fn a_policy_that_checks_no_names_holds_a_tunnel_to_none() {
    let resolver = at(&[OUT_V4]);
    let unchecked = judged(
        Policy::STANDARD.outward(Outward::NamesUnchecked),
        &resolver,
        "api.out-there:443",
    );
    assert_eq!(unchecked.unwrap().dial().addresses, None);
    let inside = judged(
        Policy::STANDARD.outward(Outward::NamesUnchecked),
        &resolver,
        "10.0.0.7:443",
    );
    assert_eq!(inside.unwrap_err().kind(), "internal");
    let anywhere = judged(
        Policy::STANDARD.outward(Outward::InternalAllowed),
        &resolver,
        "10.0.0.7:443",
    );
    assert_eq!(anywhere.unwrap().dial().addresses, None);
    assert_eq!(resolver.asked(), Vec::<String>::new());
}

#[test]
fn a_judged_tunnel_is_connected_to_the_addresses_it_is_held_to_and_nowhere_else() {
    let tunnel = judged(Policy::STANDARD, &at(&[OUT_V4]), "api.out-there:443").unwrap();
    let dial: Dial = tunnel.dial().clone();
    let dialer = ScriptedDialer::default().opening(&dial, ScriptedStream::default());
    // Dialled through the same policy, a tunnel already held to addresses
    // is judged by them, and nothing is looked up again.
    let resolver = FakeResolver::default();
    let egress = Egress::new(&dialer, &resolver, Policy::STANDARD);
    answered(egress.dial(dial.clone())).unwrap().unwrap();
    assert_eq!(dialer.dialed(), [dial]);
    assert_eq!(resolver.asked(), Vec::<String>::new());
    assert_eq!(dialer.finish(), Ok(()));
}

/// A proxy asked for a tunnel to the host it runs on would loop, or reach
/// what trusts only callers from outside from inside.
#[test]
fn a_tunnel_to_the_hosts_own_address_is_refused_unnamed() {
    let own = Policy::STANDARD.own([ip(OUT_V4)]);
    let resolver = at(&[OUT_V6, OUT_V4]);
    let refused = judged(own.clone(), &resolver, "api.out-there:443").unwrap_err();
    assert_eq!(refused, TunnelError::Inward(InwardError::Own(ip(OUT_V4))));
    assert_eq!(refused.status(), 403);
    let answer = String::from_utf8(refused.answer()).unwrap();
    assert!(!answer.contains(OUT_V4), "{answer}");
    let written = judged(
        own.outward(Outward::InternalAllowed),
        &FakeResolver::default(),
        "192.88.99.10:443",
    );
    assert_eq!(written.unwrap_err().kind(), "own");
    let elsewhere = Policy::STANDARD.own([ip("192.88.99.11")]);
    assert!(judged(elsewhere, &resolver, "api.out-there:443").is_ok());
}
