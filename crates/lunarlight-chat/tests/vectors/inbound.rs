//! The `interaction/<vendor>/…` and `reply/<vendor>/…` cases, what a chat
//! sends in and the answer to it, as the head of `vectors.rs` says them.
//!
//! Each interaction read names, past what the head of `vectors.rs` says,
//! `workspace`, `enterprise`, `parent`, `roles`, `member` and
//! `interaction`, and a command `replies_to`, `thread` and `at`, the time
//! in RFC 3339, each `null` where the service names none.
//!
//! No call is answered here yet: [`call`] answers none, and a call this
//! module answers has its `input` and what it expects written here.

use jiff::Timestamp;
use lunarlight_chat::{Cloud, Error, Inbox, Interaction, Seen, Vouched};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::Headers;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeClock, answered};
use lunarlight_webhook::{Key, Keys, openid, verify};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::acting::refused;
use crate::common::{Aimed, target, written};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Taking {
    vendor: String,
    application: Option<String>,
    prefix: Option<String>,
    own: Option<String>,
    app: Option<String>,
    cloud: Option<String>,
    at: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delivered {
    inbox: Taking,
    now: String,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: String,
    #[serde(default)]
    keys: Vec<String>,
    key_set: Option<Json>,
    seen: Option<String>,
    said: Option<String>,
    target: Option<Aimed>,
    markdown: Option<String>,
}

/// A name the vector gives.
fn named(name: Option<&str>) -> &str {
    name.unwrap()
}

fn inbox(taking: &Taking) -> Result<Inbox, Error> {
    let inbox = match taking.vendor.as_str() {
        "slack" => Inbox::slack(),
        "discord" => Inbox::discord(named(taking.application.as_deref()))?,
        "matrix" => Inbox::matrix(
            named(taking.prefix.as_deref()),
            named(taking.own.as_deref()),
        )?,
        "teams" => {
            let cloud = taking.cloud.as_deref().map_or(Cloud::Public, |name| {
                Cloud::ALL
                    .into_iter()
                    .find(|cloud| cloud.name() == name)
                    .unwrap()
            });
            Inbox::teams(named(taking.app.as_deref()), cloud)?
        }
        other => panic!("{other} takes nothing in"),
    };
    match &taking.at {
        Some(base) => inbox.at(base),
        None => Ok(inbox),
    }
}

fn seen(name: Option<&str>) -> Seen {
    match name {
        Some("everyone") => Seen::Everyone,
        _ => Seen::Asker,
    }
}

/// The delivery `delivered` carries, checked at its time as
/// `lunarlight-webhook` checks one and read; or what is expected of it
/// where it is refused.
fn received(delivered: &Delivered) -> Result<(Inbox, Vec<Interaction>), Json> {
    let inbox = inbox(&delivered.inbox).map_err(|error| refused(&error))?;
    let clock = FakeClock::at(delivered.now.parse::<Timestamp>().unwrap());
    let headers = Headers::received(delivered.headers.clone());
    let body = delivered.body.as_bytes();
    let verifier = RustCrypto::verifying().taking_rsa_from(openid::FEWEST_RSA_BITS);
    let read = if let Some(scheme) = inbox.scheme() {
        let keys: Keys = delivered
            .keys
            .iter()
            .map(|key| Key::new(Secret::new(key.clone())))
            .collect();
        let checked = verify(&verifier, &scheme, &headers, body, &keys, &clock);
        let delivery = answered(checked)
            .unwrap()
            .map_err(|refusal| json!({ "error": refusal.kind() }))?;
        inbox.read(Vouched::Delivery(&delivery), body)
    } else {
        let set = delivered.key_set.as_ref().unwrap().to_string();
        let keys = inbox
            .endorsed(set.as_bytes())
            .map_err(|error| refused(&error))?;
        let checking = inbox
            .check_token(&verifier, &headers, &keys, &clock)
            .unwrap();
        let checked = answered(checking)
            .unwrap()
            .map_err(|refusal| json!({ "error": refusal.kind() }))?;
        inbox.read(Vouched::Bot(&checked), body)
    };
    read.map(|read| (inbox, read))
        .map_err(|error| refused(&error))
}

/// An interaction as a vector expects it.
fn shown(read: &Interaction) -> Json {
    match read {
        Interaction::Ping => json!({ "kind": "ping" }),
        Interaction::Other => json!({ "kind": "other" }),
        Interaction::Command(command) => json!({
            "kind": "command",
            "name": command.name(),
            "text": command.text(),
            "options": command.options(),
            "place": command.place(),
            "user": command.user(),
            "reply": command.reply().vendor().name(),
            "service": command.reply().service(),
            "workspace": command.workspace(),
            "enterprise": command.enterprise(),
            "parent": command.parent(),
            "roles": command.roles(),
            "member": command.member(),
            "interaction": command.interaction(),
            "replies_to": command.replies_to(),
            "thread": command.thread(),
            "at": command.at().map(|at| at.to_string()),
        }),
        Interaction::Press(press) => json!({
            "kind": "press",
            "action": press.action(),
            "value": press.value(),
            "message": press.message(),
            "place": press.place(),
            "user": press.user(),
            "reply": press.reply().vendor().name(),
            "service": press.reply().service(),
            "workspace": press.workspace(),
            "enterprise": press.enterprise(),
            "parent": press.parent(),
            "roles": press.roles(),
            "member": press.member(),
            "interaction": press.interaction(),
        }),
        other => panic!("{other:?} is no interaction a vector shows"),
    }
}

/// An `interaction/` case's answer.
pub(crate) fn interaction(input: Json) -> Json {
    let delivered: Delivered = serde_json::from_value(input).unwrap();
    let (inbox, read) = match received(&delivered) {
        Ok(received) => received,
        Err(expected) => return expected,
    };
    let shown: Vec<Json> = read.iter().map(shown).collect();
    let said = delivered.said.as_deref().unwrap_or_default();
    let acknowledgement = inbox.acknowledgement(&read, seen(delivered.seen.as_deref()), said);
    json!({ "ok": { "read": shown, "acknowledgement": acknowledgement } })
}

/// A `reply/` case's answer.
pub(crate) fn replying(input: Json) -> Json {
    let mut delivered: Delivered = serde_json::from_value(input).unwrap();
    let (_, read) = match received(&delivered) {
        Ok(received) => received,
        Err(expected) => return expected,
    };
    let reply = match read.first() {
        Some(Interaction::Command(command)) => command.reply(),
        Some(Interaction::Press(press)) => press.reply(),
        other => panic!("{other:?} has no reply"),
    };
    let target = match target(delivered.target.take().unwrap()) {
        Ok(target) => target,
        Err(error) => return refused(&error),
    };
    let markdown = delivered.markdown.as_deref().unwrap();
    match target.answer(reply, markdown, seen(delivered.seen.as_deref())) {
        Ok(requests) => json!({ "ok": requests.iter().map(written).collect::<Vec<_>>() }),
        Err(error) => refused(&error),
    }
}

/// The answer to the call `name` asked with `input`, where it is one this
/// module answers.
pub(crate) fn call(_name: &str, _input: &Json) -> Option<Json> {
    None
}
