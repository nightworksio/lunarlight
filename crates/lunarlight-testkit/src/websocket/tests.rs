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
        .then_secret(Secret::new("tok"))
        .then("\"}");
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
    assert!(finished(socket.receive()).is_err());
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
         - asked, and not scripted: a receive, where the script has a message of hello\n\
         - asked, and not scripted: B: 1 bytes, where the script has a message of hello\n\
         - asked, and not scripted: open wss://third.example/\n\
         - scripted, and not asked: open wss://other.example/\n\
         - scripted, and not asked: a message of hello\n\
         - scripted, and not asked: a ping"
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
