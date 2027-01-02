use std::future::ready;
use std::task::Poll;

use lunarlight_port::poll_once;
use lunarlight_secret::Secret;

use super::*;

/// A connection that keeps what it was asked to do, and answers at once.
#[derive(Default)]
struct Kept {
    asked: Vec<String>,
    secured: bool,
}

impl Stream for Kept {
    fn read(
        &mut self,
        buffer: &mut [u8],
    ) -> impl Future<Output = Result<usize, SocketError>> + Send {
        self.asked.push(format!("read {}", buffer.len()));
        ready(Ok(0))
    }

    fn write(&mut self, text: SecretText) -> impl Future<Output = Result<(), SocketError>> + Send {
        self.asked.push(format!("C: {}", text.expose().as_str()));
        ready(Ok(()))
    }

    fn start_tls(&mut self) -> impl Future<Output = Result<(), SocketError>> + Send {
        self.secured = true;
        self.asked.push("TLS".to_owned());
        ready(Ok(()))
    }

    fn secured(&self) -> bool {
        self.secured
    }

    fn close(&mut self) -> impl Future<Output = ()> + Send {
        self.asked.push("CLOSE".to_owned());
        ready(())
    }
}

impl WebSocket for Kept {
    fn send(&mut self, text: SecretText) -> impl Future<Output = Result<(), SocketError>> + Send {
        self.asked.push(format!("T: {}", text.expose().as_str()));
        ready(Ok(()))
    }

    fn send_binary(
        &mut self,
        bytes: Vec<u8>,
    ) -> impl Future<Output = Result<(), SocketError>> + Send {
        self.asked.push(format!("B: {}", bytes.len()));
        ready(Ok(()))
    }

    fn receive(&mut self) -> impl Future<Output = Result<Received, SocketError>> + Send {
        self.asked.push("receive".to_owned());
        ready(Ok(Received::Heard))
    }

    fn ping(&mut self) -> impl Future<Output = Result<bool, SocketError>> + Send {
        self.asked.push("ping".to_owned());
        ready(Ok(true))
    }

    fn close(&mut self, code: u16) -> impl Future<Output = ()> + Send {
        self.asked.push(format!("CLOSE {code}"));
        ready(())
    }
}

fn now<T>(future: impl Future<Output = T>) -> T {
    match poll_once(future) {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("a kept connection answers at once"),
    }
}

fn login() -> SecretText {
    SecretText::plain("AUTH PLAIN ").and_secret(Secret::new("hunter2"))
}

#[test]
fn a_stream_writes_a_secret_only_once_it_is_secured() {
    let dial = Dial::plain("mail.example", 587).unwrap();
    let mut guarded = Guarded::stream(Kept::default(), &dial);
    now(guarded.write(SecretText::plain("EHLO me"))).unwrap();
    let refused = now(guarded.write(login())).unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(refused.place(), "mail.example:587");
    assert_eq!(
        refused.reason(),
        "the connection is not secured yet, so no secret is written over it"
    );
    assert!(!guarded.secured());
    now(guarded.start_tls()).unwrap();
    assert!(guarded.secured());
    now(guarded.write(login())).unwrap();
    assert_eq!(now(guarded.read(&mut [0; 4])), Ok(0));
    now(Stream::close(&mut guarded));
    assert_eq!(
        guarded.inner.asked,
        [
            "C: EHLO me",
            "TLS",
            "C: AUTH PLAIN hunter2",
            "read 4",
            "CLOSE"
        ]
    );
}

#[test]
fn a_stream_whose_dial_allows_cleartext_writes_a_secret_plain() {
    let dial = Dial::plain("localhost", 25).unwrap().cleartext_allowed();
    let mut guarded = Guarded::stream(Kept::default(), &dial);
    now(guarded.write(login())).unwrap();
    assert_eq!(guarded.inner.asked, ["C: AUTH PLAIN hunter2"]);
}

#[test]
fn a_socket_sends_a_secret_over_wss_alone_unless_cleartext_is_allowed() {
    let identify = || {
        SecretText::plain("{\"token\":\"")
            .and_secret(Secret::new("tok"))
            .and("\"}")
    };
    let plain = Handshake::new("ws://gateway.example/");
    let mut guarded = Guarded::socket(Kept::default(), &plain);
    now(guarded.send(SecretText::plain("{}"))).unwrap();
    let refused = now(guarded.send(identify())).unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(refused.place(), "ws://gateway.example/");
    now(guarded.send_binary(vec![1, 2])).unwrap();
    assert_eq!(now(guarded.receive()), Ok(Received::Heard));
    assert_eq!(now(guarded.ping()), Ok(true));
    now(WebSocket::close(&mut guarded, 1000));
    assert_eq!(
        guarded.inner.asked,
        ["T: {}", "B: 2", "receive", "ping", "CLOSE 1000"]
    );

    for handshake in [
        Handshake::new("wss://gateway.example/"),
        Handshake::new("WSS://gateway.example/"),
        plain.cleartext_allowed(),
    ] {
        let mut guarded = Guarded::socket(Kept::default(), &handshake);
        now(guarded.send(identify())).unwrap();
        assert_eq!(guarded.inner.asked, ["T: {\"token\":\"tok\"}"]);
    }
}

#[test]
fn a_guard_shows_where_it_goes_and_nothing_of_the_connection() {
    let dial = Dial::tls("mail.example", 465).unwrap();
    let guarded = Guarded::stream(Kept::default(), &dial);
    assert_eq!(
        format!("{guarded:?}"),
        "Guarded { place: \"mail.example:465\", cleartext: false, .. }"
    );
    let handshake = Handshake::new("wss://gateway.example/?token=given");
    let guarded = Guarded::socket(Kept::default(), &handshake);
    assert_eq!(
        format!("{guarded:?}"),
        "Guarded { place: \"wss://gateway.example/?[REDACTED]\", cleartext: false, .. }"
    );
}
