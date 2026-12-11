//! The suites against adapters that reach nothing: each case that needs a
//! connection fails and says so, and the one that asks for none passes.
//! The suites' own passing is shown by an adapter's test, over loopback.

use std::net::{IpAddr, Ipv4Addr};

use super::*;
use crate::{ScriptedDialer, ScriptedWebSockets, answered};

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

#[test]
fn what_was_sent_and_what_was_read_are_both_named() {
    let named = received(&Received::Heard, &Received::Closed(Some(1000)));
    assert_eq!(
        named.unwrap_err().to_string(),
        "Closed(1000) was sent, and Heard received"
    );
}
