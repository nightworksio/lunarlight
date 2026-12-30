//! Discord's side of a session, scripted, and a bot that keeps what its
//! session hands it.

use std::fmt;
use std::future::ready;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_gateway::discord::{Dispatch, Event, Handler, Resumable};
use lunarlight_gateway::{Error, Flow, Lost};
use lunarlight_socket::Received;

use super::Keeping;
use crate::ScriptedWebSocket;
use crate::held::Held;

/// Discord's greeting, which asks for a heartbeat every forty seconds.
pub const HELLO: &str = r#"{"op":10,"d":{"heartbeat_interval":40000}}"#;
/// The identify a bot of the token `bot-token` sends, with the intents
/// of messages alone.
pub const IDENTIFY: &str = r#"{"op":2,"d":{"token":"bot-token","intents":512,"properties":{"os":"linux","browser":"my-bot","device":"my-bot"}}}"#;
/// Discord's ready, the session `abc` at the place 1.
pub const READY: &str = r#"{"op":0,"s":1,"t":"READY","d":{"session_id":"abc","resume_gateway_url":"wss://resume.discord.gg"}}"#;

/// A socket Discord greets and takes the session up on.
#[must_use]
pub fn greeted() -> ScriptedWebSocket {
    ScriptedWebSocket::default()
        .receives(Received::Text(HELLO.to_owned()))
        .expects(IDENTIFY)
        .receives(Received::Text(READY.to_owned()))
}

/// A bot that keeps each event its session hands it, in order, and the
/// last place it was told to keep, and stops the session on the first
/// event it was told to stop on. Its clones are one bot.
///
/// A dispatch, a lost connection and a frame that was not read are each
/// kept as the [`Event`] a session's `next` answers with.
#[derive(Clone)]
pub struct FakeDiscordBot {
    kept: Keeping<Event>,
    resumable: Arc<Held<Option<Resumable>>>,
}

impl FakeDiscordBot {
    /// A bot that serves on after every event.
    #[must_use]
    pub fn new() -> Self {
        Self::stopping_on(|_| false)
    }

    /// A bot that stops its session on the first event `stop` answers yes
    /// of.
    #[must_use]
    pub fn stopping_on(stop: impl Fn(&Event) -> bool + Send + Sync + 'static) -> Self {
        Self {
            kept: Keeping::new(stop),
            resumable: Arc::default(),
        }
    }

    /// Each event it was handed, in the order it was.
    #[must_use]
    pub fn seen(&self) -> Vec<Event> {
        self.kept.seen()
    }

    /// The place it was last told to keep, which another session takes this
    /// one up from, where it was told one.
    #[must_use]
    pub fn resumable(&self) -> Option<Resumable> {
        self.resumable.lock().clone()
    }
}

impl Default for FakeDiscordBot {
    fn default() -> Self {
        Self::new()
    }
}

/// How many events it was handed: an event may carry what a person wrote.
impl fmt::Debug for FakeDiscordBot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeDiscordBot")
            .field("seen", &self.kept.count())
            .finish_non_exhaustive()
    }
}

impl Handler for FakeDiscordBot {
    fn dispatched(&self, dispatch: Dispatch) -> impl Future<Output = Flow> + Send {
        self.kept.handed(Event::Dispatch(dispatch))
    }

    fn lost(&self, cause: &Lost, wait: Duration) -> impl Future<Output = Flow> + Send {
        let cause = cause.clone();
        self.kept.handed(Event::Lost { cause, wait })
    }

    fn unreadable(&self, error: &Error) -> impl Future<Output = Flow> + Send {
        self.kept.handed(Event::Unreadable(error.clone()))
    }

    fn resumable(&self, resumable: &Resumable) -> impl Future<Output = ()> + Send {
        *self.resumable.lock() = Some(resumable.clone());
        ready(())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_gateway::discord::{Driven, GATEWAY, Identify, Session, Settings};
    use lunarlight_secret::Secret;

    use super::*;
    use crate::{FakeRandom, ScriptedWebSockets, StoppedClock, StoppedTimer};

    /// A dispatch Discord sends past the ready, at the place 2.
    const CREATED: &str = r#"{"op":0,"s":2,"t":"MESSAGE_CREATE","d":{"content":"hi"}}"#;

    /// What `bot` makes of a session over `sockets`, and the names of the
    /// dispatches it was handed, or how each other event was.
    fn served(bot: &FakeDiscordBot, sockets: &ScriptedWebSockets) -> Vec<String> {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let identify = Identify::new(1 << 9).properties("linux", "my-bot", "my-bot");
        let token = Secret::new("bot-token".to_owned());
        let session = Session::new(token, identify, Settings::new(), FakeRandom::of([]));
        let mut driven = Driven::new(session, sockets, &clock, &timer);
        assert_eq!(timer.ran(driven.serve(bot)).unwrap(), Ok(()));
        let named = |event: Event| match event {
            Event::Dispatch(dispatch) => dispatch.name().to_owned(),
            Event::Lost { cause, wait } => format!("lost {} {}s", cause.kind(), wait.as_secs()),
            other => format!("{other:?}"),
        };
        bot.seen().into_iter().map(named).collect()
    }

    #[test]
    fn a_bot_keeps_what_it_is_handed_and_stops_where_it_was_told() {
        let created = Received::Text(CREATED.to_owned());
        let sockets = ScriptedWebSockets::default().opening(GATEWAY, greeted().receives(created));
        let bot = FakeDiscordBot::stopping_on(
            |event| matches!(event, Event::Dispatch(dispatch) if dispatch.name() == "MESSAGE_CREATE"),
        );
        // Its clone is the one bot, which keeps into the same list.
        let one = bot.clone();
        assert_eq!(served(&one, &sockets), ["READY", "MESSAGE_CREATE"]);
        assert_eq!(bot.seen().len(), 2);
        let kept = bot.resumable().map(|kept| kept.sequence());
        assert_eq!(kept, Some(2));
        assert_eq!(sockets.finish(), Ok(()));
        assert_eq!(format!("{bot:?}"), "FakeDiscordBot { seen: 2, .. }");
    }

    #[test]
    fn a_bot_keeps_a_lost_connection_and_a_frame_not_read() {
        let socket = ScriptedWebSocket::default().receives(Received::Binary(vec![1]));
        let sockets = ScriptedWebSockets::default()
            .unreached(GATEWAY)
            .opening(GATEWAY, socket);
        let bot = FakeDiscordBot::stopping_on(|event| matches!(event, Event::Unreadable(_)));
        let seen = served(&bot, &sockets);
        assert_eq!(seen[0], "lost unopened 1s");
        assert!(seen[1].starts_with("Unreadable("), "{seen:?}");
        assert_eq!(seen.len(), 2);
        assert_eq!(bot.resumable(), None);
        assert_eq!(sockets.finish(), Ok(()));
        // A bot told nothing to stop on serves on.
        let event = bot.seen().pop().unwrap();
        let serving = FakeDiscordBot::default();
        assert_eq!(serving.kept.keep(event), Flow::On);
        assert_eq!(serving.seen().len(), 1);
    }
}
