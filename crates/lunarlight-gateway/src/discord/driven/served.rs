//! A driven Discord session served to a handler, over scripted sockets on
//! fake time.

use std::time::Duration;

use lunarlight_secret::Secret;
use lunarlight_socket::Received;
use lunarlight_testkit::{FakeRandom, ScriptedWebSockets, StoppedClock, StoppedTimer};

use super::{Dispatch, Driven, Error, Flow, Handler, Lost, Resumable, Session};
use crate::discord::{GATEWAY, Identify, Settings};
use crate::driven::testing::{Held, Noted};
use crate::error::Reason;
use lunarlight_testkit::gateway::discord::greeted;

const CREATED: &str = r#"{"op":0,"s":2,"t":"MESSAGE_CREATE","d":{"content":"hi"}}"#;
const TYPING: &str = r#"{"op":0,"t":"TYPING_START","d":{}}"#;

fn text(frame: &str) -> Received {
    Received::Text(frame.to_owned())
}

fn carried<'a>(
    held: &'a Held,
    sockets: &'a ScriptedWebSockets,
) -> Driven<FakeRandom, &'a ScriptedWebSockets, &'a StoppedClock, &'a StoppedTimer> {
    let identify = Identify::new(1 << 9).properties("linux", "my-bot", "my-bot");
    let token = Secret::new("bot-token".to_owned());
    let session = Session::new(token, identify, Settings::new(), FakeRandom::of([]));
    Driven::new(session, sockets, &held.clock, &held.timer)
}

impl Handler for Noted {
    fn dispatched(&self, dispatch: Dispatch) -> impl Future<Output = Flow> + Send {
        std::future::ready(self.note(dispatch.name().to_owned()))
    }

    fn lost(&self, cause: &Lost, wait: Duration) -> impl Future<Output = Flow> + Send {
        std::future::ready({
            let flow = self.note("LOST".to_owned());
            self.note(format!("{} {}s", cause.kind(), wait.as_secs()));
            flow
        })
    }

    fn unreadable(&self, error: &Error) -> impl Future<Output = Flow> + Send {
        std::future::ready(self.unread(error))
    }

    async fn resumable(&self, resumable: &Resumable) {
        self.note(format!("kept {}", resumable.sequence()));
    }
}

#[test]
fn each_dispatch_is_handed_over_and_the_place_kept_after_it_until_the_bot_stops() {
    let held = Held::new();
    let socket = greeted().receives(text(TYPING)).receives(text(CREATED));
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let mut driven = carried(&held, &sockets);
    let bot = Noted::stopping_on("MESSAGE_CREATE");
    assert_eq!(held.ran(driven.serve(&bot)), Ok(()));
    // A dispatch with no sequence number moves the place on not at all.
    assert_eq!(
        bot.seen(),
        [
            "READY",
            "kept 1",
            "TYPING_START",
            "MESSAGE_CREATE",
            "kept 2"
        ]
    );
    assert_eq!(held.seconds(), 0);
    // Stopped, the session stands where it was, and is served again.
    assert_eq!(
        driven.session().resumable().map(|kept| kept.sequence()),
        Some(2)
    );
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_lost_connection_is_handed_over_and_served_on_from_unless_the_bot_stops() {
    let held = Held::new();
    let sockets = ScriptedWebSockets::default()
        .unreached(GATEWAY)
        .opening(GATEWAY, greeted());
    let mut driven = carried(&held, &sockets);
    let bot = Noted::stopping_on("READY");
    // A reference to a handler is one, and hands each event on.
    let lent = &bot;
    assert_eq!(held.ran(driven.serve::<&Noted>(&lent)), Ok(()));
    assert_eq!(bot.seen(), ["LOST", "unopened 1s", "READY", "kept 1"]);
    assert_eq!(held.seconds(), 1);
    assert_eq!(sockets.finish(), Ok(()));
    // A bot that stops on the loss is not connected again.
    let held = Held::new();
    let sockets = ScriptedWebSockets::default().unreached(GATEWAY);
    let mut driven = carried(&held, &sockets);
    let bot = Noted::stopping_on("LOST");
    assert_eq!(held.ran(driven.serve(&bot)), Ok(()));
    assert_eq!(bot.seen(), ["LOST", "unopened 1s"]);
    assert_eq!(sockets.opened().len(), 1);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_frame_not_read_is_handed_over_and_a_session_that_stops_ends_the_serving() {
    let held = Held::new();
    let socket = greeted()
        .receives(Received::Binary(vec![1]))
        .receives(Received::Closed(Some(4004)));
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let mut driven = carried(&held, &sockets);
    let bot = Noted::stopping_on("nothing");
    let lent = &bot;
    let stopped = held.ran(driven.serve::<&Noted>(&lent)).unwrap_err();
    assert_eq!(
        (stopped.reason(), stopped.code()),
        (Reason::Closed, Some(4004))
    );
    let seen = bot.seen();
    assert_eq!(seen[..2], ["READY", "kept 1"]);
    assert!(seen[2].starts_with("unreadable "), "{seen:?}");
    assert_eq!(seen.len(), 3);
    // Served again, it answers the stop at once.
    let again = held.ran(driven.serve(&bot)).unwrap_err();
    assert_eq!(again.code(), Some(4004));
    assert_eq!(sockets.finish(), Ok(()));
}

/// A bot that minds what is dispatched alone, and leaves the rest to what a
/// handler does unless it says otherwise.
struct Minding(Noted);

impl Handler for Minding {
    fn dispatched(&self, dispatch: Dispatch) -> impl Future<Output = Flow> + Send {
        std::future::ready(self.0.note(dispatch.name().to_owned()))
    }
}

#[test]
fn a_bot_that_minds_dispatches_alone_is_served_on_past_a_loss_and_a_frame_not_read() {
    let held = Held::new();
    let socket = greeted()
        .receives(Received::Binary(vec![1]))
        .receives(Received::Closed(Some(4004)));
    let sockets = ScriptedWebSockets::default()
        .unreached(GATEWAY)
        .opening(GATEWAY, socket);
    let mut driven = carried(&held, &sockets);
    let bot = Minding(Noted::stopping_on("nothing"));
    let stopped = held.ran(driven.serve(&bot)).unwrap_err();
    assert_eq!(stopped.code(), Some(4004));
    assert_eq!(bot.0.seen(), ["READY"]);
    assert_eq!(held.seconds(), 1);
    assert_eq!(sockets.finish(), Ok(()));
}
