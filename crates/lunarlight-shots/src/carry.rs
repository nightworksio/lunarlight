//! A run carried over one socket to the browser, a call at a time, and
//! the policy that socket is held to.

use std::collections::VecDeque;
use std::time::Duration;

use lunarlight_browser::{CLOSE, Effect, Failed, Frame, Page, Shots, Unprepared};
use lunarlight_clock::Clock;
use lunarlight_egress::{Hosts, NotAHost, Outward, Policy};
use lunarlight_egress_tokio::Blocking;
use lunarlight_http::HttpError;
use lunarlight_secret::SecretText;
use lunarlight_socket::{Handshake, Received, WebSockets};

use crate::endpoint::Endpoint;

/// The socket a run is carried over, each call of it blocking.
pub trait Socket {
    /// Sends `frame` as a text message.
    ///
    /// # Errors
    ///
    /// Where the socket is closed or broke off.
    fn send(&mut self, frame: Frame) -> Result<(), HttpError>;

    /// What arrived next, waiting at most `wait`, or nothing where nothing
    /// arrived in that time.
    ///
    /// # Errors
    ///
    /// Where the socket broke off.
    fn receive(&mut self, wait: Duration) -> Result<Option<Received>, HttpError>;

    /// Closes it with `code`.
    fn close(&mut self, code: u16);
}

impl Socket for Blocking {
    fn send(&mut self, frame: Frame) -> Result<(), HttpError> {
        Self::send(self, SecretText::plain(frame.into_string()))
    }

    fn receive(&mut self, wait: Duration) -> Result<Option<Received>, HttpError> {
        Self::receive(self, wait)
    }

    fn close(&mut self, code: u16) {
        Self::close(self, code);
    }
}

/// The policy the connection to `endpoint` is held to: its host and no
/// other, which is this machine, reached directly.
///
/// A policy lists hosts and not ports, so the port is kept by the command
/// itself, which opens one socket, to the endpoint.
///
/// # Errors
///
/// Where the endpoint's host is none a policy lists, which no endpoint
/// that was read has.
pub fn policy(endpoint: &Endpoint) -> Result<Policy, NotAHost> {
    let hosts = Hosts::new([endpoint.host()])?;
    Ok(Policy::STANDARD
        .outward(Outward::InternalAllowed)
        .only(hosts))
}

/// The socket to `endpoint`, opened by `sockets` and held to `policy`,
/// reading no message longer than `most` bytes. The address is sent in
/// cleartext, which is how a browser on this machine is reached.
///
/// # Errors
///
/// What the socket was refused with.
pub fn open<W: WebSockets>(
    sockets: &W,
    policy: &Policy,
    endpoint: &Endpoint,
    most: usize,
) -> Result<Blocking, HttpError> {
    let handshake = Handshake::new(SecretText::plain(endpoint.as_str()))
        .at_most(most)
        .cleartext_allowed();
    Blocking::open(sockets, handshake, policy)
}

/// What a run came to for one page.
#[derive(Debug)]
pub enum Shot {
    /// The page, whole, and each of its marked elements.
    Page(Page),
    /// The page was not shot.
    Failed(Failed),
    /// A step before the pages was not carried out, and no page is shot.
    Unprepared(Unprepared),
}

/// `shots` carried over `socket` to its end by `clock`, what each page
/// came to handed to `each` as it comes, and the socket closed. It
/// answers what the socket was lost to, where it was.
///
/// A socket that closes or breaks off ends the run, each page left
/// failing as closed.
pub fn carry<S: Socket, C: Clock>(
    mut shots: Shots,
    socket: &mut S,
    clock: &C,
    mut each: impl FnMut(Shot),
) -> Option<HttpError> {
    let mut lost = None;
    let mut effects: VecDeque<Effect> = shots.start(clock.now()).into();
    loop {
        while let Some(effect) = effects.pop_front() {
            match effect {
                Effect::Send(frame) => {
                    if let Err(error) = socket.send(frame) {
                        lost = lost.or(Some(error));
                        effects.extend(shots.closed());
                    }
                }
                Effect::Page(page) => each(Shot::Page(page)),
                Effect::Failed(failed) => each(Shot::Failed(failed)),
                Effect::Unprepared(step) => each(Shot::Unprepared(step)),
                // How long to wait, and that the run is over, are asked
                // of the run itself, below.
                _ => {}
            }
        }
        // A run that is over waits for nothing.
        let Some(until) = shots.deadline() else {
            socket.close(CLOSE);
            return lost;
        };
        let left = until.duration_since(clock.now());
        let left = Duration::try_from(left).unwrap_or(Duration::ZERO);
        effects.extend(match socket.receive(left) {
            Ok(Some(Received::Text(text))) => shots.received(clock.now(), &text),
            Ok(Some(Received::Closed(_))) => shots.closed(),
            // Nothing, a ping, a pong or bytes: neither protocol says
            // anything so, and the run is asked what its time has come to.
            Ok(_) => shots.tick(clock.now()),
            Err(error) => {
                lost = lost.or(Some(error));
                shots.closed()
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_browser::{Plan, Protocol};
    use lunarlight_clock::SystemClock;
    use lunarlight_testkit::{ScriptedWebSocket, ScriptedWebSockets};

    use super::*;

    const URL: &str = "ws://127.0.0.1:9222/devtools/browser/guid-1";
    const CREATE: &str =
        r#"{"id":1,"method":"Target.createTarget","params":{"url":"about:blank"}}"#;

    #[test]
    fn a_run_is_carried_over_a_socket_whose_calls_block() {
        let endpoint = Endpoint::read(URL).unwrap();
        let policy = policy(&endpoint).unwrap();
        let socket = ScriptedWebSocket::default()
            .expects(CREATE)
            .receives(Received::Closed(Some(1001)));
        let sockets = ScriptedWebSockets::default().opening(URL, socket);
        let mut blocking = open(&sockets, &policy, &endpoint, 1024).unwrap();
        let opened = sockets.opened();
        assert_eq!(opened.len(), 1);
        assert_eq!(opened[0].url.expose().as_str(), URL);
        assert_eq!((opened[0].most, opened[0].cleartext), (1024, true));

        let shots = Shots::new(Plan::new(["https://a.example/"]).unwrap(), Protocol::Cdp);
        let mut came = Vec::new();
        let lost = carry(shots, &mut blocking, &SystemClock, |shot| {
            came.push(format!("{shot:?}"));
        });
        assert!(lost.is_none(), "{lost:?}");
        assert_eq!(
            came,
            ["Failed(Failed { index: 0, url: Address(https://a.example/), reason: Closed })"]
        );
        let transcript = sockets.transcript();
        let closed = format!("CLOSE {CLOSE}");
        assert_eq!(transcript.last(), Some(&closed), "{transcript:?}");
        assert!(sockets.finish().is_ok(), "the script was not followed");
    }

    #[test]
    fn the_policy_lists_the_endpoints_host_alone_and_lets_it_lead_inward() {
        let endpoint = Endpoint::read("ws://127.0.0.1:9222/devtools/browser/guid-1").unwrap();
        let policy = policy(&endpoint).unwrap();
        let hosts = policy.hosts.clone().unwrap();
        assert_eq!(hosts.iter().collect::<Vec<_>>(), ["127.0.0.1"]);
        assert_eq!(policy.outward, Outward::InternalAllowed);
        let rest = Policy {
            hosts: None,
            outward: Policy::STANDARD.outward,
            ..policy
        };
        assert_eq!(rest, Policy::STANDARD);
        for text in ["ws://[::1]:9222/session", "ws://localhost:9222/session"] {
            let endpoint = Endpoint::read(text).unwrap();
            let listed = super::policy(&endpoint).unwrap().hosts.unwrap();
            assert!(listed.lists(endpoint.host()), "{text}");
            assert!(!listed.lists("browser.example"), "{text}");
        }
    }
}
