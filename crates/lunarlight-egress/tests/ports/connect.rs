//! A connection held to the policy, as a request is.

use lunarlight_egress::outward::Inward;
use lunarlight_egress::{Egress, Hosts, Outward, Policy};
use lunarlight_http::UnansweredKind;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_socket::{
    Dial, Dialer as _, Handshake, Received, Stream as _, WebSocket as _, WebSockets as _,
};
use lunarlight_testkit::{
    FakeResolver, ScriptedDialer, ScriptedStream, ScriptedWebSocket, ScriptedWebSockets, answered,
};

use crate::shared::{OUT_V4, OUT_V6, at, ip};

const MAIL: &str = "api.out-there";

fn plain() -> Dial {
    Dial::plain(MAIL, 587).unwrap()
}

fn held(mut dial: Dial, addresses: &[&str]) -> Dial {
    dial.addresses = Some(addresses.iter().map(|written| ip(written)).collect());
    dial
}

/// A password, as a protocol older than SASL sends one.
fn password() -> SecretText {
    SecretText::plain("PASS ")
        .and_secret(Secret::new("hunter2"))
        .and("\r\n")
}

/// What `policy` makes of `dial`, with names looked up through `resolver`.
fn judged(policy: Policy, resolver: &FakeResolver, dial: Dial) -> Result<Dial, Inward> {
    answered(Egress::new((), resolver, policy).dialing(dial)).unwrap()
}

#[test]
fn a_dial_is_held_to_the_addresses_its_host_was_checked_against() {
    let dialer = ScriptedDialer::default().opening(&plain(), ScriptedStream::default());
    let egress = Egress::new(&dialer, at(&[OUT_V4, OUT_V6]), Policy::STANDARD);
    answered(egress.dial(plain())).unwrap().unwrap();
    assert_eq!(dialer.dialed(), [held(plain(), &[OUT_V4, OUT_V6])]);
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_dial_to_an_internal_address_is_refused_and_never_made() {
    let dialer = ScriptedDialer::default();
    let egress = Egress::new(&dialer, at(&[OUT_V4, "10.0.0.7"]), Policy::STANDARD);
    let refused = answered(egress.dial(plain())).unwrap().err().unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(refused.url(), "api.out-there:587");
    assert_eq!(
        refused.reason(),
        "its host stands for an address that is not on the internet"
    );
    let literal = Dial::tls("127.0.0.1", 465).unwrap();
    let refused = answered(egress.dial(literal)).unwrap().err().unwrap();
    assert_eq!(refused.url(), "127.0.0.1:465");
    assert_eq!(dialer.dialed(), []);
}

#[test]
fn a_dial_is_judged_by_the_rules_a_request_is() {
    let resolver = at(&[OUT_V4]);
    let local = Dial::plain("printer.local", 25).unwrap();
    assert_eq!(
        judged(Policy::STANDARD, &resolver, local.clone()),
        Err(Inward::SpecialUse("local"))
    );
    let here = Dial::plain("localhost", 25).unwrap();
    let looked_up = Policy::STANDARD.special_use_looked_up();
    assert!(matches!(
        judged(looked_up, &resolver, here),
        Err(Inward::Internal(_))
    ));
    let listed = Policy::STANDARD.only(Hosts::new(["other.out-there"]).unwrap());
    assert_eq!(
        judged(listed, &resolver, plain()),
        Err(Inward::Unlisted(MAIL.to_owned()))
    );
    assert_eq!(resolver.asked(), Vec::<String>::new(), "nobody was asked");
    let unresolved = FakeResolver::default().failing(MAIL, "no answer");
    let failed = judged(Policy::STANDARD, &unresolved, plain()).unwrap_err();
    assert_eq!(failed.unanswered(), UnansweredKind::Unconnected);
    let upper = Dial::plain("API.Out-There.", 587).unwrap();
    let listed = Policy::STANDARD.only(Hosts::new([MAIL]).unwrap());
    assert!(judged(listed.outward(Outward::InternalAllowed), &resolver, upper).is_ok());
}

#[test]
fn a_dial_held_to_addresses_already_is_judged_by_them() {
    let resolver = FakeResolver::default();
    let kept = judged(Policy::STANDARD, &resolver, held(plain(), &[OUT_V4]));
    assert_eq!(kept, Ok(held(plain(), &[OUT_V4])));
    let inward = judged(Policy::STANDARD, &resolver, held(plain(), &["192.168.0.1"]));
    assert!(matches!(inward, Err(Inward::Internal(_))));
    let other = held(Dial::plain(OUT_V4, 25).unwrap(), &[OUT_V6]);
    assert_eq!(
        judged(Policy::STANDARD, &resolver, other),
        Err(Inward::Nowhere)
    );
    let unchecked = Policy::STANDARD.outward(Outward::NamesUnchecked);
    let kept = judged(unchecked.clone(), &resolver, held(plain(), &[OUT_V4]));
    assert_eq!(kept, Ok(held(plain(), &[OUT_V4])));
    assert_eq!(resolver.asked(), Vec::<String>::new());
    let written = judged(unchecked.clone(), &resolver, plain());
    assert_eq!(
        written,
        Ok(plain()),
        "where names go unchecked nothing is held"
    );
    let internal = Dial::plain("10.1.2.3", 25).unwrap();
    assert!(judged(unchecked, &resolver, internal.clone()).is_err());
    let anywhere = judged(
        Policy::STANDARD.outward(Outward::InternalAllowed),
        &resolver,
        internal.clone(),
    );
    assert_eq!(anywhere, Ok(internal));
}

#[test]
fn a_stream_writes_no_secret_before_tls_unless_its_dial_allows_cleartext() {
    let stream = ScriptedStream::default()
        .expects("EHLO me\r\n")
        .upgrades()
        .expects("PASS hunter2\r\n");
    let dialer = ScriptedDialer::default().opening(&plain(), stream);
    let egress = Egress::new(&dialer, at(&[OUT_V4]), Policy::STANDARD);
    let mut stream = answered(egress.dial(plain())).unwrap().unwrap();
    answered(stream.write("EHLO me\r\n".into()))
        .unwrap()
        .unwrap();
    let refused = answered(stream.write(password())).unwrap().unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(
        refused.reason(),
        "the connection is not secured yet, so no secret is written over it"
    );
    answered(stream.start_tls()).unwrap().unwrap();
    answered(stream.write(password())).unwrap().unwrap();
    assert_eq!(dialer.finish(), Ok(()));

    let local = plain().cleartext_allowed();
    let dialer = ScriptedDialer::default().opening(
        &local,
        ScriptedStream::default().expects("PASS hunter2\r\n"),
    );
    let egress = Egress::new(&dialer, at(&[OUT_V4]), Policy::STANDARD);
    let mut stream = answered(egress.dial(local)).unwrap().unwrap();
    answered(stream.write(password())).unwrap().unwrap();
    assert_eq!(dialer.finish(), Ok(()));
}

/// What `policy` makes of `handshake`, with names looked up through
/// `resolver`.
fn opened(
    policy: Policy,
    resolver: &FakeResolver,
    handshake: Handshake,
) -> Result<Handshake, Inward> {
    answered(Egress::new((), resolver, policy).opening(handshake)).unwrap()
}

#[test]
fn a_handshake_is_judged_as_a_request_to_its_web_url_and_spelled_back() {
    let resolver = at(&[OUT_V4]);
    let ticket =
        SecretText::plain("WSS://api.out-there/socket?ticket=").and_secret(Secret::new("t-1"));
    let handshake = opened(Policy::STANDARD, &resolver, Handshake::new(ticket)).unwrap();
    assert_eq!(
        handshake.url.expose().as_str(),
        "wss://api.out-there/socket?ticket=t-1"
    );
    assert_eq!(
        handshake.url.redacted(),
        "wss://api.out-there/socket?ticket=[REDACTED]"
    );
    assert_eq!(handshake.addresses, Some(vec![ip(OUT_V4)]));
    let spelled = opened(
        Policy::STANDARD,
        &resolver,
        Handshake::new("ws://api.out-there:80"),
    );
    assert_eq!(
        spelled.unwrap().url.expose().as_str(),
        "ws://api.out-there/"
    );
    for (url, why) in [
        ("https://api.out-there/", Inward::Nameless),
        ("wss://user@api.out-there/", Inward::Addressed),
        ("wss://localhost./", Inward::SpecialUse("localhost")),
        // A browser reads each of these as a URL of `api.out-there`, and
        // no adapter opens a socket to it: each is refused as the adapters
        // read it, so nothing is judged that is not opened.
        (
            "wss://api.out-there\\@elsewhere.example/",
            Inward::Addressed,
        ),
        ("wss:///api.out-there/", Inward::Nameless),
        ("wss://api.out-there/a b", Inward::Nameless),
        ("wss://api.out-there:/", Inward::Nameless),
    ] {
        let refused = opened(Policy::STANDARD, &resolver, Handshake::new(url));
        assert_eq!(refused, Err(why), "{url}");
    }
}

#[test]
fn a_socket_that_is_not_secured_carries_no_secret_unless_it_allows_cleartext() {
    let resolver = at(&[OUT_V4]);
    let signed = Handshake::new("ws://api.out-there/")
        .header("authorization", SecretText::secret(Secret::new("tok")));
    assert_eq!(
        opened(Policy::STANDARD, &resolver, signed.clone()),
        Err(Inward::Cleartext)
    );
    assert!(opened(Policy::STANDARD, &resolver, signed.cleartext_allowed()).is_ok());
    let secured = Handshake::new("wss://api.out-there/")
        .header("authorization", SecretText::secret(Secret::new("tok")));
    assert!(opened(Policy::STANDARD, &resolver, secured).is_ok());

    let url = "ws://api.out-there/";
    let sockets = ScriptedWebSockets::default().opening(
        url,
        ScriptedWebSocket::default()
            .expects("{}")
            .receives(Received::Heard),
    );
    let egress = Egress::new(&sockets, resolver, Policy::STANDARD);
    let mut socket = answered(egress.open(Handshake::new(url))).unwrap().unwrap();
    answered(socket.send("{}".into())).unwrap().unwrap();
    let identify = SecretText::plain("{\"token\":\"")
        .and_secret(Secret::new("tok"))
        .and("\"}");
    let refused = answered(socket.send(identify)).unwrap().unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(answered(socket.receive()).unwrap(), Ok(Received::Heard));
    assert_eq!(sockets.opened()[0].addresses, Some(vec![ip(OUT_V4)]));
    assert_eq!(sockets.finish(), Ok(()));
    let refused = answered(egress.open(Handshake::new("ws://10.0.0.1/")))
        .unwrap()
        .err()
        .unwrap();
    assert_eq!(refused.url(), "ws://10.0.0.1/");
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
}

#[test]
fn a_socket_reads_no_message_longer_than_the_policy_reads_a_body() {
    let resolver = at(&[OUT_V4]);
    let policy = || Policy {
        body_most: 4096,
        ..Policy::STANDARD
    };
    let asked = Handshake::new("wss://api.out-there/").at_most(1 << 20);
    assert_eq!(opened(policy(), &resolver, asked).unwrap().most, 4096);
    let less = Handshake::new("wss://api.out-there/").at_most(512);
    assert_eq!(opened(policy(), &resolver, less).unwrap().most, 512);
    let past = Policy {
        body_most: usize::MAX,
        ..Policy::STANDARD
    };
    let whole = Handshake::new("wss://api.out-there/").at_most(usize::MAX);
    assert_eq!(
        opened(past, &resolver, whole).unwrap().most,
        Policy::MOST_BODY_BYTES
    );
}

#[test]
fn a_dial_to_the_hosts_own_address_is_refused_and_never_made() {
    let dialer = ScriptedDialer::default();
    let own = Policy::STANDARD.own([ip(OUT_V4)]);
    let egress = Egress::new(&dialer, at(&[OUT_V6, OUT_V4]), own.clone());
    let refused = answered(egress.dial(plain())).unwrap().err().unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(
        refused.reason(),
        "its host stands for an address of this host's own"
    );
    assert_eq!(dialer.dialed(), []);
    let resolver = FakeResolver::default();
    let written = Dial::plain(OUT_V4, 25).unwrap();
    for policy in [
        own.clone(),
        own.clone().outward(Outward::NamesUnchecked),
        own.clone().outward(Outward::InternalAllowed),
    ] {
        assert_eq!(
            judged(policy, &resolver, written.clone()),
            Err(Inward::Own(ip(OUT_V4)))
        );
    }
    let kept = held(plain(), &[OUT_V4]);
    assert_eq!(
        judged(
            own.clone().outward(Outward::InternalAllowed),
            &resolver,
            kept
        ),
        Err(Inward::Own(ip(OUT_V4)))
    );
    // Where nothing is looked up, a name is not known to lead here.
    assert_eq!(
        judged(own.outward(Outward::NamesUnchecked), &resolver, plain()),
        Ok(plain())
    );
}
