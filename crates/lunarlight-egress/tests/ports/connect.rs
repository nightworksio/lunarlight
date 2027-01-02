//! A connection held to the policy, as a request is.

use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use lunarlight_egress::outward::InwardError;
use lunarlight_egress::{Egress, Hosts, Outward, Policy};
use lunarlight_http::{UnansweredKind, UnconnectedKind};
use lunarlight_port::poll_once;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_socket::{
    Dial, Dialer as _, Handshake, Received, Stream as _, WebSocket as _, WebSockets as _,
};
use lunarlight_testkit::{
    FakeResolver, ScriptedDialer, ScriptedStream, ScriptedWebSocket, ScriptedWebSockets,
    StoppedClock, StoppedTimer, answered,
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
fn judged(policy: Policy, resolver: &FakeResolver, dial: Dial) -> Result<Dial, InwardError> {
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
    assert_eq!(refused.place(), "api.out-there:587");
    assert_eq!(
        refused.reason(),
        "its host stands for an address that is not on the internet"
    );
    let literal = Dial::tls("127.0.0.1", 465).unwrap();
    let refused = answered(egress.dial(literal)).unwrap().err().unwrap();
    assert_eq!(refused.place(), "127.0.0.1:465");
    assert_eq!(dialer.dialed(), []);
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_dial_is_judged_by_the_rules_a_request_is() {
    let resolver = at(&[OUT_V4]);
    let local = Dial::plain("printer.local", 25).unwrap();
    assert_eq!(
        judged(Policy::STANDARD, &resolver, local.clone()),
        Err(InwardError::SpecialUse("local"))
    );
    let here = Dial::plain("localhost", 25).unwrap();
    let looked_up = Policy::STANDARD.special_use_looked_up();
    assert!(matches!(
        judged(looked_up, &resolver, here),
        Err(InwardError::Internal(_))
    ));
    let listed = Policy::STANDARD.only(Hosts::new(["other.out-there"]).unwrap());
    assert_eq!(
        judged(listed, &resolver, plain()),
        Err(InwardError::Unlisted(MAIL.to_owned()))
    );
    assert_eq!(resolver.asked(), Vec::<String>::new(), "nobody was asked");
    let unresolved = FakeResolver::default().failing(MAIL, "no answer");
    let failed = judged(Policy::STANDARD, &unresolved, plain()).unwrap_err();
    assert_eq!(failed.unanswered(), UnansweredKind::Unconnected);
    let upper = Dial::plain("API.Out-There.", 587).unwrap();
    let listed = Policy::STANDARD.only(Hosts::new([MAIL]).unwrap());
    assert!(judged(listed.outward(Outward::InternalAllowed), &resolver, upper).is_ok());
}

/// Where names go unchecked, a special-use name is refused as it is written,
/// though the policy would have one looked up and the dial says where it
/// leads: nobody looked, so nobody knows that it leads there.
#[test]
fn a_dial_of_a_special_use_name_is_refused_where_names_go_unchecked() {
    let resolver = FakeResolver::default();
    let policy = Policy::STANDARD
        .outward(Outward::NamesUnchecked)
        .special_use_looked_up();
    let printer = || Dial::plain("printer.local", 25).unwrap();
    for dial in [printer(), held(printer(), &[OUT_V4])] {
        assert_eq!(
            judged(policy.clone(), &resolver, dial),
            Err(InwardError::SpecialUse("local"))
        );
    }
    assert_eq!(resolver.asked(), Vec::<String>::new());
}

#[test]
fn a_dial_held_to_addresses_already_is_judged_by_them() {
    let resolver = FakeResolver::default();
    let kept = judged(Policy::STANDARD, &resolver, held(plain(), &[OUT_V4]));
    assert_eq!(kept, Ok(held(plain(), &[OUT_V4])));
    let inward = judged(Policy::STANDARD, &resolver, held(plain(), &["192.168.0.1"]));
    assert!(matches!(inward, Err(InwardError::Internal(_))));
    let other = held(Dial::plain(OUT_V4, 25).unwrap(), &[OUT_V6]);
    assert_eq!(
        judged(Policy::STANDARD, &resolver, other),
        Err(InwardError::Nowhere)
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
) -> Result<Handshake, InwardError> {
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
        ("https://api.out-there/", InwardError::Nameless),
        ("wss://user@api.out-there/", InwardError::Addressed),
        ("wss://localhost./", InwardError::SpecialUse("localhost")),
        // A browser reads each of these as a URL of `api.out-there`, and
        // no adapter opens a socket to it: each is refused as the adapters
        // read it, so nothing is judged that is not opened.
        (
            "wss://api.out-there\\@elsewhere.example/",
            InwardError::Addressed,
        ),
        ("wss:///api.out-there/", InwardError::Nameless),
        ("wss://api.out-there/a b", InwardError::Nameless),
        ("wss://api.out-there:/", InwardError::Nameless),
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
        Err(InwardError::Cleartext)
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
    assert_eq!(refused.place(), "ws://10.0.0.1/");
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
}

/// A token named `GATEWAY_TOKEN`, bound to `hosts`.
fn bound(hosts: &[&str]) -> Secret<String> {
    let token: Secret<String> = Secret::named("GATEWAY_TOKEN", "tok-4f9a");
    token.only_to(hosts).unwrap()
}

/// The kind, the secret and the host of a refusal for a bound secret, which
/// shows no value.
fn misdirected(refused: Option<InwardError>) -> (&'static str, String, String) {
    let Some(InwardError::Misdirected(refused)) = refused else {
        panic!("not refused for its secret: {refused:?}");
    };
    assert!(!format!("{refused} {refused:?}").contains("tok-4f9a"));
    let named = |name: Option<&str>| name.unwrap_or_default().to_owned();
    (
        refused.kind(),
        named(refused.secret()),
        named(refused.host()),
    )
}

/// Whichever policy judges it, and before its name is looked up.
#[test]
fn a_handshake_is_let_go_only_where_every_secret_it_carries_may() {
    let there = "wss://evil.out-there/?ticket=";
    let refused = (
        "unlisted",
        "GATEWAY_TOKEN".to_owned(),
        "evil.out-there".to_owned(),
    );
    for outward in [
        Outward::Only,
        Outward::NamesUnchecked,
        Outward::InternalAllowed,
    ] {
        let token = || bound(&["api.out-there"]);
        let header = Handshake::new(there).header("authorization", SecretText::secret(token()));
        let ticket = Handshake::new(SecretText::plain(there).and_secret(token()));
        for handshake in [header, ticket] {
            let resolver = at(&[OUT_V4]);
            let policy = Policy::STANDARD.outward(outward);
            let answer = opened(policy, &resolver, handshake.cleartext_allowed());
            assert_eq!(misdirected(answer.err()), refused, "{outward:?}");
            assert!(resolver.asked().is_empty(), "{:?}", resolver.asked());
        }
    }
}

/// The URL as the policy spells it is the one asked, so a name in another
/// script is the host its A-labels name.
#[test]
fn a_handshake_is_held_to_the_host_the_policy_spells() {
    let resolver = FakeResolver::default().with("xn--bcher-kva.out-there", [ip(OUT_V6)]);
    let token = SecretText::secret(bound(&["xn--bcher-kva.out-there"]));
    let handshake = Handshake::new("wss://b\u{fc}cher.out-there/").header("authorization", token);
    assert!(opened(Policy::STANDARD, &resolver, handshake).is_ok());
}

/// What opens it is told which secret it was, as a request's client is.
#[test]
fn a_connection_refused_for_its_secret_is_never_made_and_says_which() {
    let dialer = ScriptedDialer::default();
    let egress = Egress::new(&dialer, at(&[OUT_V4]), Policy::STANDARD);
    let writing = plain().writing(&bound(&["mail.out-there"]));
    let refused = answered(egress.dial(writing)).unwrap().err().unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    let why = refused.misdirected().unwrap();
    assert_eq!((why.kind(), why.host()), ("unlisted", Some(MAIL)));
    assert_eq!(dialer.dialed(), []);
    assert_eq!(dialer.finish(), Ok(()));

    let sockets = ScriptedWebSockets::default();
    let egress = Egress::new(&sockets, at(&[OUT_V4]), Policy::STANDARD);
    let token = SecretText::secret(bound(&["mail.out-there"]));
    let handshake = Handshake::new("wss://api.out-there/").header("authorization", token);
    let refused = answered(egress.open(handshake)).unwrap().err().unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    let why = refused.misdirected().unwrap();
    assert_eq!(why.secret(), Some("GATEWAY_TOKEN"));
    assert_eq!(sockets.opened().len(), 0);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_dial_is_let_go_only_where_every_secret_it_writes_may() {
    let resolver = at(&[OUT_V4]);
    let writing = |hosts: &[&str]| plain().writing(&bound(hosts));
    assert!(judged(Policy::STANDARD, &resolver, writing(&[MAIL])).is_ok());
    let resolver = at(&[OUT_V4]);
    let refused = judged(Policy::STANDARD, &resolver, writing(&["mail.out-there"]));
    assert_eq!(misdirected(refused.err()).0, "unlisted");
    let clear = writing(&[MAIL]).cleartext_allowed();
    let refused = judged(Policy::STANDARD, &resolver, clear);
    assert_eq!(misdirected(refused.err()).0, "plain");
    assert!(resolver.asked().is_empty(), "{:?}", resolver.asked());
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
    assert_eq!(dialer.finish(), Ok(()));
    let resolver = FakeResolver::default();
    let written = Dial::plain(OUT_V4, 25).unwrap();
    for policy in [
        own.clone(),
        own.clone().outward(Outward::NamesUnchecked),
        own.clone().outward(Outward::InternalAllowed),
    ] {
        assert_eq!(
            judged(policy, &resolver, written.clone()),
            Err(InwardError::Own(ip(OUT_V4)))
        );
    }
    let kept = held(plain(), &[OUT_V4]);
    assert_eq!(
        judged(
            own.clone().outward(Outward::InternalAllowed),
            &resolver,
            kept
        ),
        Err(InwardError::Own(ip(OUT_V4)))
    );
    // Where nothing is looked up, a name is not known to lead here.
    assert_eq!(
        judged(own.outward(Outward::NamesUnchecked), &resolver, plain()),
        Ok(plain())
    );
}

/// A resolver on `clock` where the host stands for an address once `after`
/// has passed, timing each connection there.
fn late(clock: &StoppedClock, after: u64) -> (FakeResolver, StoppedTimer) {
    let timer = StoppedTimer::new(clock);
    let resolver = FakeResolver::default()
        .late(MAIL, [ip(OUT_V4)], Duration::from_secs(after), &timer)
        .timing(&timer);
    (resolver, timer)
}

#[test]
fn a_dial_is_held_to_one_connect_over_the_lookup_and_the_opening() {
    let clock = StoppedClock::default();
    let (resolver, timer) = late(&clock, 6);
    let dialer = ScriptedDialer::default().silent(&plain());
    let egress = Egress::new(&dialer, &resolver, Policy::STANDARD);
    let mut dialing = pin!(egress.dial(plain()));
    assert!(poll_once(dialing.as_mut()).is_pending());
    // Looked up after six of the ten seconds; the dial has the rest.
    clock.advance(Duration::from_secs(6));
    assert!(poll_once(dialing.as_mut()).is_pending());
    assert_eq!(dialer.dialed(), [held(plain(), &[OUT_V4])]);
    clock.advance(Duration::from_secs(3));
    assert!(poll_once(dialing.as_mut()).is_pending());
    clock.advance(Duration::from_secs(1));
    let Poll::Ready(Err(passed)) = poll_once(dialing.as_mut()) else {
        panic!("the dial is still waiting after the policy's connect");
    };
    assert_eq!(passed.unconnected(), Some(UnconnectedKind::TimedOut));
    assert_eq!(passed.reason(), Policy::CONNECT_PASSED);
    assert_eq!(passed.place(), "api.out-there:587");
    assert_eq!(
        timer.waits(),
        [Duration::from_secs(6), Policy::STANDARD.connect.get()]
    );
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_handshake_is_held_to_one_connect_and_one_done_as_it_passes_is_taken() {
    let url = "wss://api.out-there/";
    let clock = StoppedClock::default();
    let (resolver, _timer) = late(&clock, 7);
    let sockets = ScriptedWebSockets::default().silent(url);
    let egress = Egress::new(&sockets, &resolver, Policy::STANDARD);
    let mut opening = pin!(egress.open(Handshake::new(url)));
    assert!(poll_once(opening.as_mut()).is_pending());
    clock.advance(Duration::from_secs(9));
    assert!(poll_once(opening.as_mut()).is_pending());
    clock.advance(Duration::from_secs(1));
    let Poll::Ready(Err(passed)) = poll_once(opening.as_mut()) else {
        panic!("the handshake is still waiting after the policy's connect");
    };
    assert_eq!(passed.unanswered(), UnansweredKind::TimedOut);
    assert_eq!(passed.reason(), Policy::CONNECT_PASSED);
    assert_eq!(passed.place(), url);
    assert_eq!(sockets.finish(), Ok(()));

    // Looked up as the time passes, and opened at once: it is taken.
    let clock = StoppedClock::default();
    let (resolver, _timer) = late(&clock, 10);
    let sockets = ScriptedWebSockets::default().opening(url, ScriptedWebSocket::default());
    let egress = Egress::new(&sockets, &resolver, Policy::STANDARD);
    let mut opening = pin!(egress.open(Handshake::new(url)));
    assert!(poll_once(opening.as_mut()).is_pending());
    clock.advance(Duration::from_secs(10));
    assert!(matches!(poll_once(opening.as_mut()), Poll::Ready(Ok(_))));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_host_that_looks_nothing_up_holds_its_own_opening() {
    let names_unchecked = Policy::STANDARD.outward(Outward::NamesUnchecked);
    let dialer = ScriptedDialer::default().silent(&plain());
    let egress = Egress::hosted(&dialer, names_unchecked.clone()).unwrap();
    let mut dialing = pin!(egress.dial(plain()));
    assert!(poll_once(dialing.as_mut()).is_pending());
    assert_eq!(dialer.dialed(), [plain()]);
    assert_eq!(dialer.finish(), Ok(()));
    let url = "wss://api.out-there/";
    let sockets = ScriptedWebSockets::default().silent(url);
    let egress = Egress::hosted(&sockets, names_unchecked).unwrap();
    let mut opening = pin!(egress.open(Handshake::new(url)));
    assert!(poll_once(opening.as_mut()).is_pending());
    assert_eq!(sockets.finish(), Ok(()));
}
