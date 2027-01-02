use std::future::{pending, ready};

use lunarlight_http::{Headers, Response};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_socket::WebSocket;
use lunarlight_testkit::{FakeRandom, ScriptedWebSockets, StoppedClock, StoppedTimer, answered};

use super::*;
use crate::driven::testing::Held;
use crate::slack::{Session as Slack, Settings};

const SECOND: Duration = Duration::from_secs(1);

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

/// A socket whose pings answer as it is told, and which receives nothing.
struct Pinged(Option<bool>);

impl WebSocket for Pinged {
    async fn send(&mut self, _: SecretText) -> Result<(), SocketError> {
        ready(Ok(())).await
    }

    async fn send_binary(&mut self, _: Vec<u8>) -> Result<(), SocketError> {
        ready(Ok(())).await
    }

    async fn receive(&mut self) -> Result<Received, SocketError> {
        pending().await
    }

    async fn ping(&mut self) -> Result<bool, SocketError> {
        let place = SecretText::plain("wss://chat.example/");
        let broken = SocketError::new(lunarlight_http::UnansweredKind::Broken, &place, "gone");
        ready(self.0.ok_or(broken)).await
    }

    async fn close(&mut self, _: u16) {}
}

fn linked(ping: Option<bool>) -> Linked<u8> {
    Linked::new(1, Box::new(Pinged(ping)), at(0))
}

#[test]
fn a_silent_socket_is_pinged_once_and_lost_after_as_long_again() {
    let mut link = linked(Some(true));
    assert_eq!(link.judged(SECOND * 30), Some(at(30)));
    assert_eq!(answered(link.alive(at(29), SECOND * 30)), Ok(true));
    assert!(!link.pinged);
    assert_eq!(answered(link.alive(at(30), SECOND * 30)), Ok(true));
    assert!(link.pinged);
    assert_eq!(link.judged(SECOND * 30), Some(at(60)));
    assert_eq!(answered(link.alive(at(59), SECOND * 30)), Ok(true));
    assert_eq!(answered(link.alive(at(60), SECOND * 30)), Ok(false));
    link.heard(at(61));
    assert!(!link.pinged);
    assert_eq!(link.judged(SECOND * 30), Some(at(91)));
}

#[test]
fn a_socket_that_cannot_ping_is_never_judged_and_one_whose_ping_fails_is_lost() {
    let mut link = linked(Some(false));
    assert_eq!(answered(link.alive(at(30), SECOND * 30)), Ok(true));
    assert_eq!(link.judged(SECOND * 30), None);
    assert_eq!(answered(link.alive(at(900), SECOND * 30)), Ok(true));
    let mut link = linked(None);
    assert_eq!(answered(link.alive(at(30), SECOND * 30)), Ok(false));
}

#[test]
fn no_socket_is_judged_by_a_silence_of_zero() {
    let mut link = linked(Some(true));
    assert_eq!(link.judged(Duration::ZERO), None);
    assert_eq!(answered(link.alive(at(0), Duration::ZERO)), Ok(true));
    assert_eq!(answered(link.alive(at(900), Duration::ZERO)), Ok(true));
    assert!(!link.pinged);
    assert_eq!(until(None, at(5), &[link], Duration::ZERO), None);
}

#[test]
fn a_driver_waits_for_the_soonest_of_the_session_and_its_sockets() {
    let links = [
        linked(Some(true)),
        Linked::new(2, Box::new(Pinged(Some(true))), at(10)),
    ];
    let silence = SECOND * 30;
    assert_eq!(until(Some(at(20)), at(5), &links, silence), Some(at(20)));
    assert_eq!(until(Some(at(40)), at(5), &links, silence), Some(at(30)));
    assert_eq!(until(Some(at(5)), at(5), &links, silence), Some(at(30)));
    assert_eq!(until(None, at(5), &links, silence), Some(at(30)));
    assert_eq!(
        until(Some(at(40)), at(5), &[] as &[Linked<u8>], silence),
        Some(at(40))
    );
    assert_eq!(until(None, at(5), &[] as &[Linked<u8>], silence), None);
}

#[test]
fn what_a_socket_received_comes_before_the_time_and_the_time_comes_where_none_did() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let mut links = [linked(Some(true))];
    let heard = timer
        .ran(first(&mut links, Some(at(7)), &clock, &timer))
        .unwrap();
    assert!(matches!(heard, Heard::Time));
    assert_eq!(clock.now(), at(7));
    let late = timer
        .ran(first(&mut links, Some(at(3)), &clock, &timer))
        .unwrap();
    assert!(matches!(late, Heard::Time));
    assert_eq!(clock.now(), at(7));
    assert_eq!(
        timer.ran(first(&mut links, None, &clock, &timer)).err(),
        Some(lunarlight_testkit::StillWaiting)
    );
}

/// A Slack session, not started.
fn slack() -> Slack<FakeRandom> {
    Slack::new(
        Secret::new("app-level-token".to_owned()),
        Settings::new(),
        FakeRandom::of([]),
    )
    .unwrap()
}

// A wait that came to nothing is a turn of the loop, which a test of the
// loop never sees end where the wait is done wrong: so a wait is asked here
// one at a time.
#[test]
fn a_wait_runs_to_the_deadline_and_a_deadline_come_is_ticked() {
    let held = Held::new();
    let sockets = ScriptedWebSockets::default();
    // Asked once for a connection it was not given, it waits before it
    // asks again.
    let mut session = slack();
    session.start();
    session.answered(
        held.clock.now(),
        &Ok(Response::new(500, Headers::new(), "")),
    );
    let due = session.deadline().unwrap();
    let mut driver = Driver::new(session, &sockets, &held.clock, &held.timer);
    assert_eq!(held.ran(driver.waited()), Ok(None));
    assert_eq!(held.clock.now(), due);
    assert!(driver.effects.is_empty(), "ticked before the deadline");
    assert_eq!(held.ran(driver.waited()), Ok(None));
    assert_eq!(driver.effects.len(), 1, "the deadline come was not ticked");
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_wait_for_nothing_is_not_ready() {
    let held = Held::new();
    let sockets = ScriptedWebSockets::default();
    let mut driver = Driver::new(slack(), &sockets, &held.clock, &held.timer);
    assert_eq!(held.ran(driver.waited()), Err(Error::new(Reason::NotReady)));
    assert_eq!(sockets.finish(), Ok(()));
}
