//! The targets the tests of several flows post to and read from.

use jiff::Timestamp;
use lunarlight_gateway::discord::{Dispatch, Effect, Identify, Session, Settings};
use lunarlight_http::{Method, Request};
use lunarlight_secret::Secret;
use lunarlight_testkit::FakeRandom;
use serde_json::Value as Json;

use crate::{Statuses, Target};

/// `text`, held as a secret.
pub(crate) fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

/// The dispatch a Gateway session hands over for the event `name` whose
/// data Discord wrote as `data`: read by a session from a frame of its own
/// connection, as a [`Dispatch`] can only be made.
pub(crate) fn dispatched(name: &str, data: &str) -> Dispatch {
    let mut session = Session::new(
        secret("hidden"),
        Identify::new(0),
        Settings::new(),
        FakeRandom::of([]),
    );
    drop(session.start(Timestamp::UNIX_EPOCH));
    let frame = format!(r#"{{"op":0,"s":1,"t":"{name}","d":{data}}}"#);
    let effects = session.received(Timestamp::UNIX_EPOCH, &frame).unwrap();
    match effects.as_slice() {
        [Effect::Dispatch(dispatch)] => dispatch.clone(),
        other => panic!("{other:?} is no dispatch"),
    }
}

/// A Slack channel, by a bot's token.
pub(crate) fn slack() -> Target {
    Target::slack(secret("xoxb-hidden"), "C0123").unwrap()
}

/// A Discord channel, by a bot's token.
pub(crate) fn discord() -> Target {
    Target::discord(secret("hidden"), "222").unwrap()
}

/// A Matrix room.
pub(crate) fn matrix() -> Target {
    Target::matrix("https://m.example", secret("hidden"), "!room:m.example").unwrap()
}

/// A Mastodon account, which writes statuses as the server's defaults say.
pub(crate) fn mastodon() -> Target {
    Target::mastodon("https://social.example", secret("hidden"), Statuses::new()).unwrap()
}

/// The method, the URL and the body of `request`, `null` where it has none.
pub(crate) fn sent(request: &Request) -> (Method, String, Json) {
    let body = if request.body.is_empty() {
        Json::Null
    } else {
        serde_json::from_slice(&request.body).unwrap()
    };
    (request.method, request.url.expose().to_string(), body)
}
