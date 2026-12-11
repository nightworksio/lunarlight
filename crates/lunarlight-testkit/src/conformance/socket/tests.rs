//! The suites against adapters that reach nothing: each case that needs a
//! connection fails and says so, and the one that asks for none passes.
//! The suites' own passing is shown by an adapter's test, over loopback.

use std::collections::VecDeque;
use std::future::ready;
use std::net::{IpAddr, Ipv4Addr};

use lunarlight_http::HttpError;
use lunarlight_socket::DynStream;

use super::*;
use crate::held::Held;
use crate::{ScriptedDialer, ScriptedWebSocket, ScriptedWebSockets, answered};

struct Nowhere<D>(D);

fn held_dial() -> Dial {
    let mut dial = Dial::plain("service.invalid", 25).unwrap();
    dial.addresses = Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]);
    dial
}

impl StreamPeer for Nowhere<ScriptedDialer> {
    type Dialer = ScriptedDialer;

    fn dialer(&self) -> &ScriptedDialer {
        &self.0
    }

    fn serve(&self, script: Vec<Said>, tls: bool) -> (Dial, Boxed<'static, Result<(), Failure>>) {
        assert_ne!(script.len(), 0, "every case scripts its other end");
        let dial = if tls {
            let mut dial = Dial::tls("service.invalid", 465).unwrap();
            dial.addresses = held_dial().addresses;
            dial
        } else {
            held_dial()
        };
        (dial, Box::pin(async { Ok(()) }))
    }
}

impl SocketPeer for Nowhere<ScriptedWebSockets> {
    type Sockets = ScriptedWebSockets;

    fn sockets(&self) -> &ScriptedWebSockets {
        &self.0
    }

    fn serve(&self, script: Vec<Acts>) -> (Handshake, Boxed<'static, Result<(), Failure>>) {
        assert_ne!(script.len(), 0, "every case scripts its other end");
        let mut handshake = Handshake::new("wss://service.invalid/");
        handshake.addresses = held_dial().addresses;
        (handshake, Box::pin(async { Ok(()) }))
    }
}

#[test]
fn a_dialer_that_reaches_nothing_fails_every_case_that_needs_a_connection() {
    let peer = Nowhere(ScriptedDialer::default());
    let failures = answered(stream_conformance().run(&peer))
        .unwrap()
        .unwrap_err();
    let failed: Vec<&str> = failures.cases().collect();
    assert_eq!(
        failed,
        [
            "bytes go both ways and a closed connection reads nothing",
            "tls from the first byte is said and turns no more",
            "a connection turned to tls says so and turns once",
            "tls that fails to begin secures nothing",
            "bytes received before tls are never read as if over it",
            "a read given up on loses nothing",
            "no secret is written before the stream is secured",
        ]
    );
}

#[test]
fn sockets_that_open_nothing_fail_every_case() {
    let peer = Nowhere(ScriptedWebSockets::default());
    let failures = answered(websocket_conformance().run(&peer))
        .unwrap()
        .unwrap_err();
    assert_eq!(failures.cases().count(), 7);
    assert!(
        failures
            .to_string()
            .contains("a redirect was refused without its status"),
        "{failures}"
    );
}

/// A stream that reads what its peer's script sends, a write at a time,
/// takes every write, and turns to TLS whenever it is asked; it says it is
/// secured where `says`.
struct Lax {
    left: VecDeque<Vec<u8>>,
    secured: bool,
    says: bool,
}

impl Stream for Lax {
    fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = Result<usize, HttpError>> {
        let mut count = 0;
        if let Some(front) = self.left.front_mut() {
            count = buffer.len().min(front.len());
            for (slot, byte) in buffer.iter_mut().zip(front.drain(..count)) {
                *slot = byte;
            }
            if front.is_empty() {
                self.left.pop_front();
            }
        }
        ready(Ok(count))
    }

    fn write(&mut self, _: SecretText) -> impl Future<Output = Result<(), HttpError>> {
        ready(Ok(()))
    }

    fn start_tls(&mut self) -> impl Future<Output = Result<(), HttpError>> {
        self.secured = true;
        ready(Ok(()))
    }

    fn secured(&self) -> bool {
        self.secured && self.says
    }

    fn close(&mut self) -> impl Future<Output = ()> {
        ready(())
    }
}

/// An adapter whose streams are [`Lax`], each with what the script served
/// last sends, or nothing at all where `mute`.
struct Laxly {
    says: bool,
    mute: bool,
    served: Held<(Vec<Vec<u8>>, bool)>,
}

impl Laxly {
    fn new(says: bool, mute: bool) -> Self {
        Self {
            says,
            mute,
            served: Held::default(),
        }
    }
}

impl Dialer for Laxly {
    fn dial(&self, _: Dial) -> impl Future<Output = Result<Box<dyn DynStream>, HttpError>> {
        let (sent, tls) = self.served.lock().clone();
        let left = if self.mute {
            VecDeque::new()
        } else {
            sent.into()
        };
        let stream: Box<dyn DynStream> = Box::new(Lax {
            left,
            secured: tls,
            says: self.says,
        });
        ready(Ok(stream))
    }
}

impl StreamPeer for Laxly {
    type Dialer = Self;

    fn dialer(&self) -> &Self {
        self
    }

    fn serve(&self, script: Vec<Said>, tls: bool) -> (Dial, Boxed<'static, Result<(), Failure>>) {
        let sent = script
            .into_iter()
            .filter_map(|said| match said {
                Said::Sends(bytes) => Some(bytes),
                _ => None,
            })
            .collect();
        *self.served.lock() = (sent, tls);
        let dial = if tls {
            Dial::tls("service.invalid", 465).unwrap()
        } else {
            held_dial()
        };
        (dial, Box::pin(async { Ok(()) }))
    }
}

/// The failures of the stream suite against `peer`, as they read.
fn stream_failures(peer: &Laxly) -> String {
    answered(stream_conformance().run(peer))
        .unwrap()
        .unwrap_err()
        .to_string()
}

#[test]
fn a_stream_that_turns_to_tls_whenever_asked_fails_each_case_of_tls_and_says_why() {
    let turns = stream_failures(&Laxly::new(true, false));
    for why in [
        "a secured connection was turned to TLS again",
        "a connection was turned to TLS twice",
        "bytes sent before TLS began were read as if they came over it",
    ] {
        assert!(turns.contains(why), "{turns}");
    }
    let unsaid = stream_failures(&Laxly::new(false, false));
    assert!(
        unsaid.contains("a connection turned to TLS does not say so"),
        "{unsaid}"
    );
    let mute = stream_failures(&Laxly::new(true, true));
    assert!(
        mute.contains(r#""ready\r\n" was sent, and "" read"#),
        "{mute}"
    );
}

/// Sockets that open whatever answers, and a peer that hands them a
/// handshake they open.
struct Opens(ScriptedWebSockets);

impl SocketPeer for Opens {
    type Sockets = ScriptedWebSockets;

    fn sockets(&self) -> &ScriptedWebSockets {
        &self.0
    }

    fn serve(&self, _: Vec<Acts>) -> (Handshake, Boxed<'static, Result<(), Failure>>) {
        (
            Handshake::new("wss://service.invalid/"),
            Box::pin(async { Ok(()) }),
        )
    }
}

#[test]
fn sockets_that_open_where_a_redirect_answered_fail_and_say_so() {
    let sockets = (0..7).fold(ScriptedWebSockets::default(), |sockets, _| {
        sockets.opening("wss://service.invalid/", ScriptedWebSocket::default())
    });
    let failures = answered(websocket_conformance().run(&Opens(sockets)))
        .unwrap()
        .unwrap_err();
    assert!(
        failures
            .to_string()
            .contains("a redirect answering a handshake was followed"),
        "{failures}"
    );
}

#[test]
fn what_was_sent_and_what_was_read_are_both_named() {
    let named = received(&Received::Heard, &Received::Closed(Some(1000)));
    assert_eq!(
        named.unwrap_err().to_string(),
        "Closed(1000) was sent, and Heard received"
    );
}
