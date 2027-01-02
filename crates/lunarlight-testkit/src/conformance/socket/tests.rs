//! The suites against adapters that reach nothing: each case that needs a
//! connection fails and says so, and the one that asks for none passes.
//! The suites' own passing is shown by an adapter's test, over loopback.

use std::collections::VecDeque;
use std::future::ready;
use std::net::{IpAddr, Ipv4Addr};

use lunarlight_socket::{DynStream, Guarded, SocketError};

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
    // Each case dialed, and none was scripted a connection.
    let strayed = peer.0.finish().unwrap_err().to_string();
    assert!(
        strayed.contains("asked, and not scripted: open service.invalid:25 plain"),
        "{strayed}"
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
    // Each case asked for a socket, and none was scripted one.
    let strayed = peer.0.finish().unwrap_err().to_string();
    assert!(
        strayed.contains("asked, and not scripted: open wss://service.invalid/"),
        "{strayed}"
    );
}

/// How a [`Lax`] stream answers TLS turned on in place.
#[derive(Debug, Clone, Copy)]
enum Turns {
    /// It turns whenever it is asked.
    Always,
    /// It fails to, says it is secured all the same where `claims`, and
    /// fails every write as `refuses` says, where it says.
    Never {
        claims: bool,
        refuses: Option<UnansweredKind>,
    },
    /// It says it turned, and fails at the first write over TLS, as a
    /// platform that agrees TLS then does; it reads on over TLS where
    /// `reads`, and else fails there too.
    Late { reads: bool },
}

/// A stream that reads what its peer's script sends, a write at a time,
/// takes every write, and turns to TLS as `turns` says; it says it is
/// secured where `says`.
struct Lax {
    left: VecDeque<Vec<u8>>,
    secured: bool,
    says: bool,
    turns: Turns,
}

/// Why a [`Lax`] stream fails, of the place it names.
fn lax_failure(unanswered: UnansweredKind, why: &str) -> SocketError {
    SocketError::new(unanswered, &SecretText::plain("service.invalid:25"), why)
}

impl Stream for Lax {
    fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = Result<usize, SocketError>> {
        if matches!(self.turns, Turns::Late { reads: false }) && self.secured {
            return ready(Err(lax_failure(
                UnansweredKind::Broken,
                "TLS could not be agreed",
            )));
        }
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

    fn write(&mut self, _: SecretText) -> impl Future<Output = Result<(), SocketError>> {
        ready(match self.turns {
            Turns::Never {
                refuses: Some(kind),
                ..
            } => Err(lax_failure(kind, "it refuses every write")),
            Turns::Late { .. } if self.secured => Err(lax_failure(
                UnansweredKind::Broken,
                "TLS could not be agreed",
            )),
            _ => Ok(()),
        })
    }

    fn start_tls(&mut self) -> impl Future<Output = Result<(), SocketError>> {
        ready(match self.turns {
            Turns::Always | Turns::Late { .. } => {
                self.secured = true;
                Ok(())
            }
            Turns::Never { claims, .. } => {
                self.secured = claims;
                Err(lax_failure(UnansweredKind::Broken, "TLS did not begin"))
            }
        })
    }

    fn secured(&self) -> bool {
        self.secured && self.says
    }

    fn close(&mut self) -> impl Future<Output = ()> {
        ready(())
    }
}

/// An adapter whose streams are [`Lax`], each with what the script served
/// last sends, or nothing at all where `mute`, and turning to TLS as
/// `turns` says; each is [`Guarded`] where `guards`.
struct Laxly {
    says: bool,
    mute: bool,
    turns: Turns,
    guards: bool,
    served: Held<(Vec<Vec<u8>>, bool)>,
}

impl Laxly {
    fn new(says: bool, mute: bool) -> Self {
        Self::turning(says, mute, Turns::Always)
    }

    fn turning(says: bool, mute: bool, turns: Turns) -> Self {
        Self {
            says,
            mute,
            turns,
            guards: false,
            served: Held::default(),
        }
    }

    /// One whose streams write no secret before they are secured, as what
    /// stands in front of an adapter has them.
    fn guarded() -> Self {
        Self {
            guards: true,
            ..Self::new(true, false)
        }
    }
}

impl Dialer for Laxly {
    fn dial(&self, dial: Dial) -> impl Future<Output = Result<Box<dyn DynStream>, SocketError>> {
        let (sent, tls) = self.served.lock().clone();
        let left = if self.mute {
            VecDeque::new()
        } else {
            sent.into()
        };
        let lax = Lax {
            left,
            secured: tls,
            says: self.says,
            turns: self.turns,
        };
        let stream: Box<dyn DynStream> = if self.guards {
            Box::new(Guarded::stream(lax, &dial))
        } else {
            Box::new(lax)
        };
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

#[test]
fn a_guarded_stream_that_reaches_anything_passes_the_plain_cases_alone() {
    let peer = Laxly::guarded();
    let failures = answered(stream_conformance().run(&peer))
        .unwrap()
        .unwrap_err();
    let failed: Vec<&str> = failures.cases().collect();
    assert_eq!(
        failed,
        [
            "tls from the first byte is said and turns no more",
            "a connection turned to tls says so and turns once",
            "tls that fails to begin secures nothing",
            "bytes received before tls are never read as if over it",
            "a read given up on loses nothing",
            "a dial held to no address reaches nothing",
            "a dial that writes a secret bound elsewhere reaches nothing",
        ],
        "{failures}"
    );
    assert!(
        failures
            .to_string()
            .contains("a dial held to no address reached something"),
        "{failures}"
    );
}

#[test]
fn a_stream_whose_tls_fails_and_goes_on_fails_the_case_and_says_why() {
    for (turns, why) in [
        (
            Turns::Never {
                claims: true,
                refuses: Some(UnansweredKind::Refused),
            },
            "a connection whose TLS failed says it is secured",
        ),
        (
            Turns::Never {
                claims: false,
                refuses: None,
            },
            "a secret was written over a connection whose TLS failed",
        ),
        // Where TLS failed as it began, the stream knows it: a write that
        // breaks of itself is not the refusal of a secret.
        (
            Turns::Never {
                claims: false,
                refuses: Some(UnansweredKind::Broken),
            },
            "a secret was written over a connection whose TLS failed",
        ),
        (
            Turns::Never {
                claims: false,
                refuses: Some(UnansweredKind::Refused),
            },
            "a connection whose TLS failed read on",
        ),
    ] {
        let failures = stream_failures(&Laxly::turning(true, false, turns));
        assert!(failures.contains(why), "{turns:?}: {failures}");
    }
}

/// A stream whose platform agrees TLS at the first write over it says TLS
/// began, and fails that write: what the case asks of it holds all the
/// same, and one that writes the secret, or reads on, fails the case.
#[test]
fn a_stream_whose_tls_fails_at_the_first_write_over_it_passes_the_case() {
    let case = "tls that fails to begin secures nothing";
    let late = Laxly::turning(true, false, Turns::Late { reads: false });
    let failures = answered(stream_conformance().run(&late))
        .unwrap()
        .unwrap_err();
    assert!(!failures.cases().any(|failed| failed == case), "{failures}");
    let reads = stream_failures(&Laxly::turning(true, false, Turns::Late { reads: true }));
    assert!(
        reads.contains("a connection whose TLS failed read on"),
        "{reads}"
    );
    let writes = stream_failures(&Laxly::new(true, false));
    assert!(
        writes.contains("a secret was written over a connection whose TLS failed"),
        "{writes}"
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
    let peer = Opens(sockets);
    let failures = answered(websocket_conformance().run(&peer))
        .unwrap()
        .unwrap_err();
    assert!(
        failures
            .to_string()
            .contains("a redirect answering a handshake was followed"),
        "{failures}"
    );
    // The sockets open, and hold no script for what a case does over one.
    let strayed = peer.0.finish().unwrap_err().to_string();
    assert!(
        strayed.contains("a receive, where the script has nothing more"),
        "{strayed}"
    );
}

#[test]
fn sockets_that_receive_what_was_not_sent_fail_each_case_that_reads_it() {
    let heard = || ScriptedWebSocket::default().receives(Received::Heard);
    let sockets = (0..7).fold(ScriptedWebSockets::default(), |sockets, _| {
        sockets.opening("wss://service.invalid/", heard())
    });
    let peer = Opens(sockets);
    let failures = answered(websocket_conformance().run(&peer))
        .unwrap()
        .unwrap_err();
    let failed: Vec<&str> = failures.cases().collect();
    for case in [
        "messages go both ways and a close carries its code",
        "a close sent carries its code",
    ] {
        assert!(failed.contains(&case), "{failures}");
    }
    assert!(
        failures
            .to_string()
            .contains("Text(5 bytes) was sent, and Heard received"),
        "{failures}"
    );
    // A case that reads on is answered nothing more.
    let strayed = peer.0.finish().unwrap_err().to_string();
    assert!(
        strayed.contains("a receive, where the script has nothing more"),
        "{strayed}"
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
