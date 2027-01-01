//! The targets the tests of several flows post to and read from.

use jiff::Timestamp;
use lunarlight_gateway::discord::{Effect, Identify, Session, Settings};
use lunarlight_gateway::slack::{self, Link};
use lunarlight_http::{Method, Request};
use lunarlight_secret::Secret;
use lunarlight_testkit::FakeRandom;
use lunarlight_testkit::exchange::response;
use serde_json::{Value as Json, json};

use crate::{Statuses, Target};

/// `text`, held as a secret.
pub(crate) fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

/// What a Gateway session does on the event `name` whose data Discord
/// wrote as `data`, read from a frame of its own connection, as a
/// [`Dispatch`](lunarlight_gateway::discord::Dispatch) can only be made:
/// its one dispatch, which the test that reads it holds it to be.
pub(crate) fn dispatched(name: &str, data: &str) -> Vec<Effect> {
    let mut session = Session::new(
        secret("hidden"),
        Identify::new(0),
        Settings::new(),
        FakeRandom::of([]),
    );
    drop(session.start(Timestamp::UNIX_EPOCH));
    let frame = format!(r#"{{"op":0,"s":1,"t":"{name}","d":{data}}}"#);
    session.received(Timestamp::UNIX_EPOCH, &frame).unwrap()
}

/// What a Slack session does on an envelope of `kind` whose payload Slack
/// wrote as `payload`, read from a frame of its own connection, as an
/// [`Envelope`](slack::Envelope) can only be made: its one envelope, which
/// the test that reads it holds it to be.
pub(crate) fn enveloped(kind: &str, payload: &str) -> Vec<slack::Effect> {
    let now = Timestamp::UNIX_EPOCH;
    let mut session = slack::Session::new(
        secret("xapp-hidden"),
        slack::Settings::new(),
        FakeRandom::of([]),
    )
    .unwrap();
    drop(session.start());
    let opened = r#"{"ok":true,"url":"wss://wss.slack.com/link/?ticket=1"}"#;
    drop(session.answered(now, &Ok(response(200, &[], opened))));
    let frame = format!(r#"{{"envelope_id":"e-1","type":"{kind}","payload":{payload}}}"#);
    session.received(now, Link::new(1), &frame).unwrap()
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

/// The text message `body` that `sender` wrote in a Matrix room, as the
/// event `id` a homeserver gives.
pub(crate) fn matrix_text(id: &str, sender: &str, body: &str) -> Json {
    json!({
        "type": "m.room.message", "event_id": id, "sender": sender,
        "origin_server_ts": 1_800_000_000_000_u64,
        "content": { "msgtype": "m.text", "body": body }
    })
}

/// What may be written where a vendor writes a list of `element`: a text,
/// a number, `null`, an empty object, and an object holding `element`.
/// Walked as a list, each but the last would say there is nothing in it,
/// and the last that there is what it holds.
pub(crate) fn no_lists(element: &Json) -> [Json; 5] {
    [
        json!("x"),
        json!(7),
        Json::Null,
        json!({}),
        json!({ "0": element }),
    ]
}

/// Items of a list, each closed by its own bracket, that no reader takes for
/// an object of JSON: a member named twice, half of a character, a value
/// left out, and a list.
pub(crate) const UNREADABLE: [&str; 4] = [
    r#"{"type":"m.room.message","type":"m.room.message"}"#,
    r#"{"type":"\ud800"}"#,
    r#"{"type":}"#,
    "[1]",
];

/// A Matrix event whose content nests `deep` lists, as any member of a room
/// may send one, as it is written.
pub(crate) fn nested(deep: usize) -> String {
    format!(
        r#"{{"type":"m.room.message","content":{}{}}}"#,
        "[".repeat(deep),
        "]".repeat(deep)
    )
}

/// The bodies of `requests`, as each is sent.
pub(crate) fn bodies(requests: &[Request]) -> Vec<Json> {
    requests
        .iter()
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect()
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
