use std::pin::pin;
use std::task::Poll;

use lunarlight_secret::Secret;

use super::*;
use crate::testing::finished;
use crate::{FakeClock, poll_once};

const GATEWAY: &str = "wss://gateway.example/?v=10";

#[test]
fn a_socket_speaks_as_it_was_scripted_and_is_kept() {
    let sockets = ScriptedWebSockets::default().opening(
        GATEWAY,
        ScriptedWebSocket::default()
            .receives(Received::Text("{\"op\":10}".to_owned()))
            .expects("{\"token\":\"tok\"}")
            .expects_binary([1, 2])
            .receives(Received::Heard)
            .pings(true)
            .receives(Received::Closed(Some(4000))),
    );
    let mut socket = finished(sockets.open(Handshake::new(GATEWAY))).unwrap();
    assert_eq!(
        finished(socket.receive()),
        Ok(Received::Text("{\"op\":10}".to_owned()))
    );
    let identify = SecretText::plain("{\"token\":\"")
        .and_secret(Secret::new("tok"))
        .and("\"}");
    finished(socket.send(identify)).unwrap();
    finished(socket.send_binary(vec![1, 2])).unwrap();
    assert_eq!(finished(socket.receive()), Ok(Received::Heard));
    assert_eq!(finished(socket.ping()), Ok(true));
    assert_eq!(finished(socket.receive()), Ok(Received::Closed(Some(4000))));
    assert_eq!(finished(socket.receive()), Ok(Received::Closed(Some(4000))));
    finished(socket.close(1000));
    assert_eq!(sockets.finish(), Ok(()));
    assert_eq!(
        sockets.transcript(),
        [
            "open wss://gateway.example/?[REDACTED]",
            "T: {\"token\":\"[REDACTED]\"}",
            "B: 2 bytes",
            "PING",
            "CLOSE 1000"
        ]
    );
    assert_eq!(sockets.opened(), [Handshake::new(GATEWAY)]);
    let shown = ScriptedWebSocket::default().expects("{\"token\":\"tok\"}");
    assert!(!format!("{sockets:?} {shown:?}").contains("tok\""));
    // The sockets show what they kept, as their transcript redacts it.
    assert_eq!(
        format!("{sockets:?}"),
        format!(
            "ScriptedWebSockets {{ transcript: {:?}, .. }}",
            sockets.transcript()
        )
    );
    // A socket shows the place it opened, and nothing it holds.
    assert_eq!(
        format!("{shown:?}"),
        format!(
            "ScriptedWebSocket {{ place: {:?}, .. }}",
            SecretText::plain("a scripted socket")
        )
    );
}

#[test]
fn what_strays_from_the_script_fails_and_is_named() {
    let sockets = ScriptedWebSockets::default()
        .opening(
            GATEWAY,
            ScriptedWebSocket::default().expects("hello").pings(false),
        )
        .unreached("wss://other.example/");
    let mut socket = finished(sockets.open(Handshake::new(GATEWAY))).unwrap();
    let wrong = finished(socket.send("goodbye".into())).unwrap_err();
    assert_eq!(wrong.unanswered(), UnansweredKind::Broken);
    // The other side waits for its hello, and sends nothing meanwhile.
    assert!(poll_once(socket.receive()).is_pending());
    assert!(finished(socket.send_binary(vec![7])).is_err());
    let unscripted = finished(sockets.open(Handshake::new("wss://third.example/"))).err();
    assert_eq!(
        unscripted.map(|error| error.unanswered()),
        Some(UnansweredKind::Refused)
    );
    assert_eq!(
        sockets.finish().unwrap_err().to_string(),
        "what was asked is not what was scripted\n\
         - asked, and not scripted: T: goodbye, where the script has a message of hello\n\
         - asked, and not scripted: B: 1 byte, where the script has a message of hello\n\
         - asked, and not scripted: open wss://third.example/\n\
         - scripted, and not asked: open wss://other.example/\n\
         - scripted, and not asked: a message of hello\n\
         - scripted, and not asked: a ping"
    );
}

#[test]
fn each_step_strayed_from_is_named_with_the_place_opened() {
    let sockets = ScriptedWebSockets::default()
        .opening(
            GATEWAY,
            ScriptedWebSocket::default()
                .receives(Received::Heard)
                .expects_binary([1, 2])
                .silent()
                .breaks(UnansweredKind::Broken),
        )
        .opening("wss://other.example/", ScriptedWebSocket::default());
    let mut socket = finished(sockets.open(Handshake::new(GATEWAY))).unwrap();
    let early = finished(socket.send("hello".into())).unwrap_err();
    assert_eq!(early.reason(), "the test scripted something else");
    assert_eq!(finished(socket.receive()), Ok(Received::Heard));
    assert!(finished(socket.ping()).is_err());
    finished(socket.send_binary(vec![1, 2])).unwrap();
    assert!(finished(socket.send("hello".into())).is_err());
    let mut other = finished(sockets.open(Handshake::new("wss://other.example/"))).unwrap();
    // A failure names the place opened, as the script for it does not.
    let nothing = finished(other.receive()).unwrap_err();
    assert_eq!(
        nothing.to_string(),
        "wss://other.example/ broke off before it answered: the test scripted something else"
    );
    assert_eq!(
        sockets.finish().unwrap_err().to_string(),
        "what was asked is not what was scripted\n\
         - asked, and not scripted: T: hello, where the script has S: Heard\n\
         - asked, and not scripted: PING, where the script has a binary message of 2 bytes\n\
         - asked, and not scripted: T: hello, where the script has silence\n\
         - asked, and not scripted: a receive, where the script has nothing more\n\
         - scripted, and not asked: silence\n\
         - scripted, and not asked: a socket that is broken"
    );
}

#[test]
fn a_secret_bound_elsewhere_opens_no_socket() {
    let bound = |host: &str| -> Secret<String> {
        let ticket: Secret<String> = Secret::named("TICKET", "hunter2");
        ticket.only_to([host]).unwrap()
    };
    let at = |host: &str| SecretText::plain(GATEWAY).and_secret(bound(host));
    let scripted = || {
        let socket = ScriptedWebSocket::default().receives(Received::Heard);
        ScriptedWebSockets::default().opening(at("other.example"), socket)
    };
    let sockets = scripted();
    let refused = finished(sockets.open(Handshake::new(at("other.example"))))
        .err()
        .unwrap();
    let misdirected = refused.misdirected().unwrap();
    assert_eq!(misdirected.kind(), "unlisted");
    assert_eq!(misdirected.secret(), Some("TICKET"));
    assert_eq!(misdirected.host(), Some("gateway.example"));
    assert!(!refused.to_string().contains("hunter2"));
    // It was asked for and reached nothing, so what was scripted is left.
    assert_eq!(sockets.opened().len(), 1);
    assert_eq!(sockets.transcript(), Vec::<String>::new());
    assert!(sockets.finish().is_err());
    // The same URL opens where the secret may go.
    let sockets = scripted();
    assert!(finished(sockets.open(Handshake::new(at("gateway.example")))).is_ok());
}

#[test]
fn a_binary_message_of_one_byte_is_named_in_the_singular() {
    let sockets = ScriptedWebSockets::default()
        .opening(GATEWAY, ScriptedWebSocket::default().expects_binary([1]));
    let mut socket = finished(sockets.open(Handshake::new(GATEWAY))).unwrap();
    assert!(finished(socket.send("hello".into())).is_err());
    let failed = sockets.finish().unwrap_err().to_string();
    assert!(
        failed.contains("where the script has a binary message of 1 byte\n"),
        "{failed}"
    );
}

#[test]
fn a_late_message_lost_to_a_deadline_is_received_next() {
    let clock = FakeClock::default();
    let timer = FakeTimer::new(&clock);
    let late = Received::Binary(vec![9]);
    let sockets = ScriptedWebSockets::default().opening(
        GATEWAY,
        ScriptedWebSocket::default()
            .receives_at(late.clone(), Duration::from_secs(45), &timer)
            .silent(),
    );
    let mut socket = finished(sockets.open(Handshake::new(GATEWAY))).unwrap();
    {
        let mut receive = pin!(socket.receive());
        assert_eq!(poll_once(receive.as_mut()), Poll::Pending);
    }
    clock.advance(Duration::from_secs(45));
    assert_eq!(finished(socket.receive()), Ok(late));
    let mut silence = pin!(socket.receive());
    for _ in 0..100 {
        assert!(poll_once(silence.as_mut()).is_pending());
    }
    assert_eq!(
        sockets.finish(),
        Ok(()),
        "a silence received into is the end"
    );
}

#[test]
fn an_opening_can_fail_or_never_answer_and_a_socket_break_off() {
    let held = Handshake {
        addresses: Some(Vec::new()),
        ..Handshake::new(GATEWAY)
    };
    let sockets = ScriptedWebSockets::default()
        .failing(GATEWAY, UnansweredKind::TimedOut)
        .silent("wss://slow.example/")
        .opening(
            "wss://broken.example/",
            ScriptedWebSocket::default()
                .breaks(UnansweredKind::Broken)
                .breaks(UnansweredKind::Broken),
        );
    let failed = finished(sockets.open(Handshake::new(GATEWAY)))
        .err()
        .unwrap();
    assert_eq!(failed.unanswered(), UnansweredKind::TimedOut);
    let refused = finished(sockets.open(held)).err().unwrap();
    assert_eq!(refused.reason(), "there is no address it may connect to");
    let mut never = pin!(sockets.open(Handshake::new("wss://slow.example/")));
    assert!(poll_once(never.as_mut()).is_pending());
    let mut socket = finished(sockets.open(Handshake::new("wss://broken.example/"))).unwrap();
    assert_eq!(
        finished(socket.receive()).unwrap_err().reason(),
        "the test says so"
    );
    assert!(finished(socket.ping()).is_err());
    assert_eq!(sockets.finish(), Ok(()));
}
