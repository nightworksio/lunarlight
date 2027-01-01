//! The `interaction/<vendor>/…` and `reply/<vendor>/…` cases, what a chat
//! sends in and the answer to it, as the head of `vectors.rs` says them.
//!
//! Each interaction read names, past what the head of `vectors.rs` says,
//! `workspace`, `enterprise`, `parent`, `roles`, `member` and
//! `interaction`, and a command `replies_to`, `thread` and `at`, the time
//! in RFC 3339, each `null` where the service names none. One that Teams
//! sends names `activity`, its activity's own id, as well.
//!
//! A `reply/` case may name `buttons`, as a `post` names them, which the
//! answer carries, and `parts` in place of `markdown`, each `{ "text",
//! "html" }`, a message already written, `html` where it has any.
//!
//! A delivery may name `envelope`, the kind of the Socket Mode envelope a
//! Slack app's own session received it in, and is then read with no
//! signature, from an envelope that a session read from a frame of its
//! connection: the body, which is JSON, is its payload.
//!
//! A delivery may name `gateway`, `true` where the bot's own Discord
//! Gateway session received it, and is then read with no signature, as
//! the data of an `INTERACTION_CREATE` dispatch that a session read from a
//! frame of its connection: the body as it is where it is JSON, and as a
//! JSON string where it is not.
//!
//! A member typing into a Discord option that completes is read as `{
//! "kind": "completing", "name", "focused", "typed", "place", "user",
//! "reply", "workspace", "parent", "roles" }`.
//!
//! An event of a Matrix transaction or a sync that cannot be read is
//! `{ "kind": "unreadable" }`, in its place among the others.
//!
//! The calls answered here:
//!
//! - `callback`: `input` is a delivery, as `interaction/` has it, with
//!   `target` and `callback`, `{ "defer": "asker" | "everyone" }` or `{
//!   "choices": [[name, value], …] }`, and `expect` is `{ "ok": <request>
//!   }`, the request that answers its first interaction through its
//!   callback, written as a `post/` case writes each.
//! - `at_once`: `input` is a delivery, as `interaction/` has it, with
//!   `markdown` and perhaps `buttons`, and `expect` is `{ "ok": <body> }`,
//!   the text of the body it is answered with at once, or `null` where its
//!   service shows no answer there.
//! - `completed`: `input` is a delivery of a member typing, as
//!   `interaction/` has it, with `choices`, and `expect` is `{
//!   "ok": <body> }`, the body a member's typing is answered with at once.
//! - `refusal`: `input` is a delivery with `code` and `message`, and
//!   `expect` is `{ "ok": <body> }`, the body that refuses it at once, or
//!   `null` where its service takes none.
//! - `sync`: `input` is `{ "target", "since", "wait_ms" }`, `since` the
//!   cursor or `null` for the first sync, with `messages`, how many of a
//!   room's it asks for, 20 where it is left out, and `as_asked`, whether
//!   it waits as long as it is asked to, and `expect` is `{ "ok":
//!   <request> }`, the sync of the target's room.
//! - `read_sync`: `input` is `{ "inbox", "room", "since", "body" }`, and
//!   `expect` is `{ "ok": { "interactions": [<interaction>, …], "next" }
//!   }`, the commands the sync's answer `body` gives and the cursor of the
//!   next sync.
//! - `sync_joined` and `read_joined`: as `sync` and `read_sync`, of every
//!   room the target's user is joined to, so that `read_joined` names no
//!   `room`. An `inbox` of Matrix names `own`, its user's id, or `local`,
//!   the localpart alone, with `account` where it learns the whole id. It
//!   may name `rules`, `{ "prefix_bytes", "transaction_bytes",
//!   "after_blanks" }`, each of which may be left out.
//! - `pressed_answer`: `input` is
//!   `{ "target", "inbox", "since", "body" }`, a `read_joined` whose
//!   first command is the one asked about, and `expect` is
//!   `{ "ok": <request> }`, the request for the message it replies to.
//!   Or, in place of `since` and `body`, `kept`, what was kept of the
//!   command: `{ "reply", "answer", "user" }`, the reply as
//!   `answer_written` has one, the message it replies to and who gave it.
//! - `read_press`: `input` is a `pressed_answer`'s with `status`,
//!   `headers` and `answer`, the answer to that request, its body `null`
//!   where it was longer than is read. `expect` is `{ "ok": null }` where
//!   the command presses nothing, or `{ "ok": { "press", "relates" } }`,
//!   the press as an `interaction/` case shows one and the
//!   `m.relates_to` of an answer to it. With `own`, the id of the user
//!   whose answers are pressed, it is read for a caller with no inbox.
//! - `answer_written`: `input` is `{ "target", "reply", "parts" }`, the
//!   reply `{ "room", "event", "thread" }` as it was kept, `thread` where
//!   the command was given in one, and each part `{ "text", "html" }`, a
//!   message already written, `html` where it has any; with `seen` and
//!   `buttons` as a `reply/` case has them, and `keys`, the transaction id
//!   of each part in order, where the caller keeps them. `expect` is `{ "ok":
//!   [<request>, …] }`, the requests that answer.

use jiff::Timestamp;
use std::time::Duration;

use lunarlight_chat::{
    Account, Callback, Cloud, CommandRules, Completing, Cursor, Error, Inbox, Interaction,
    Pressing, Reply, Seen, Syncing, Vendor, Vouched, Written,
};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_gateway::discord::{Dispatch, Effect, Identify, Session, Settings};
use lunarlight_gateway::slack::{self, Envelope, Link};
use lunarlight_http::{Headers, IdempotencyKey};
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeRandom, StoppedClock, answered};
use lunarlight_webhook::{Key, Keys, openid, verify};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::acting::{outcome, refused};
use crate::common::{Aimed, Pressed, button, response, target, written};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Taking {
    vendor: String,
    application: Option<String>,
    prefix: Option<String>,
    own: Option<String>,
    local: Option<String>,
    account: Option<String>,
    app: Option<String>,
    cloud: Option<String>,
    issuer: Option<String>,
    at: Option<String>,
    rules: Option<Ruling>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ruling {
    prefix_bytes: Option<usize>,
    transaction_bytes: Option<usize>,
    #[serde(default)]
    after_blanks: bool,
}

impl Ruling {
    fn rules(&self) -> CommandRules {
        let mut rules = CommandRules::new();
        if let Some(bytes) = self.prefix_bytes {
            rules = rules.prefix_bytes(bytes);
        }
        if let Some(bytes) = self.transaction_bytes {
            rules = rules.transaction_bytes(bytes);
        }
        if self.after_blanks {
            rules = rules.after_blanks();
        }
        rules
    }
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
    #[serde(default)]
    gateway: bool,
    envelope: Option<String>,
    parts: Option<Vec<Line>>,
    #[serde(default)]
    buttons: Vec<Pressed>,
}

/// A name the vector gives.
fn named(name: Option<&str>) -> &str {
    name.unwrap()
}

fn inbox(taking: &Taking) -> Result<Inbox, Error> {
    let inbox = match taking.vendor.as_str() {
        "slack" => Inbox::slack(),
        "discord" => Inbox::discord(named(taking.application.as_deref()))?,
        "matrix" => {
            let prefix = named(taking.prefix.as_deref());
            let rules = taking.rules.as_ref().map(Ruling::rules);
            let inbox = match (&taking.own, &taking.local, rules) {
                (Some(own), None, None) => Inbox::matrix(prefix, own)?,
                (Some(own), None, Some(rules)) => Inbox::matrix_with(prefix, own, rules)?,
                (None, Some(local), None) => Inbox::matrix_local(prefix, local)?,
                (None, Some(local), Some(rules)) => Inbox::matrix_local_with(prefix, local, rules)?,
                _ => panic!("a Matrix inbox names its own user or its localpart"),
            };
            match &taking.account {
                Some(id) => inbox.owned_by(&Account::kept(Vendor::Matrix, id)?)?,
                None => inbox,
            }
        }
        "teams" => {
            let cloud = taking.cloud.as_deref().map_or(Cloud::Public, |name| {
                Cloud::ALL
                    .into_iter()
                    .find(|cloud| cloud.name() == name)
                    .unwrap()
            });
            let inbox = Inbox::teams(named(taking.app.as_deref()), cloud)?;
            match &taking.issuer {
                Some(issuer) => inbox.issued_by(issuer)?,
                None => inbox,
            }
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

/// The `INTERACTION_CREATE` a Gateway session hands over for `body`, read
/// from a frame of its own connection, as a [`Dispatch`] can only be made:
/// `body` as its data where it is JSON, and as a JSON string where it is
/// not.
fn dispatched(body: &str) -> Dispatch {
    let data = match serde_json::from_str::<Json>(body) {
        Ok(_) => body.to_owned(),
        Err(_) => Json::from(body).to_string(),
    };
    let mut session = Session::new(
        Secret::new("bot-test-token".to_owned()),
        Identify::new(0),
        Settings::new(),
        FakeRandom::of([]),
    );
    drop(session.start(Timestamp::UNIX_EPOCH));
    let frame = format!(r#"{{"op":0,"s":1,"t":"INTERACTION_CREATE","d":{data}}}"#);
    match session
        .received(Timestamp::UNIX_EPOCH, &frame)
        .unwrap()
        .as_slice()
    {
        [Effect::Dispatch(dispatch)] => dispatch.clone(),
        other => panic!("{other:?} is no dispatch"),
    }
}

/// The envelope of `kind` a Socket Mode session hands over whose payload is
/// `body`, read from a frame of its own connection, as an [`Envelope`] can
/// only be made.
fn enveloped(kind: &str, body: &str) -> Envelope {
    let now = Timestamp::UNIX_EPOCH;
    let token = Secret::new("xapp-test-token".to_owned());
    let mut session =
        slack::Session::new(token, slack::Settings::new(), FakeRandom::of([])).unwrap();
    drop(session.start());
    let opened = r#"{"ok":true,"url":"wss://wss.slack.com/link/?ticket=1"}"#;
    let opened = response(200, Vec::new(), Some(opened.to_owned()));
    drop(session.answered(now, &Ok(opened)));
    let frame = format!(r#"{{"envelope_id":"e-1","type":"{kind}","payload":{body}}}"#);
    match session
        .received(now, Link::new(1), &frame)
        .unwrap()
        .as_slice()
    {
        [slack::Effect::Envelope(envelope)] => envelope.clone(),
        other => panic!("{other:?} is no envelope"),
    }
}

/// The delivery `delivered` carries, checked at its time as
/// `lunarlight-webhook` checks one and read; or what is expected of it
/// where it is refused.
fn received(delivered: &Delivered) -> Result<(Inbox, Vec<Interaction>), Json> {
    let inbox = inbox(&delivered.inbox).map_err(|error| refused(&error))?;
    let clock = StoppedClock::at(delivered.now.parse::<Timestamp>().unwrap());
    let headers = Headers::received(delivered.headers.clone());
    let body = delivered.body.as_bytes();
    let verifier = RustCrypto::verifying().taking_rsa_from(openid::FEWEST_RSA_BITS);
    let read = if delivered.gateway {
        inbox.read_dispatch(&dispatched(&delivered.body))
    } else if let Some(kind) = &delivered.envelope {
        inbox.read_envelope(&enveloped(kind, &delivered.body))
    } else if let Some(scheme) = inbox.scheme() {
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
    let activity = match read {
        Interaction::Command(command) => command.activity(),
        Interaction::Press(press) => press.activity(),
        _ => None,
    };
    let mut shown = said(read);
    if let Some(activity) = activity {
        shown["activity"] = json!(activity);
    }
    shown
}

/// What `read` says, but for its activity.
fn said(read: &Interaction) -> Json {
    match read {
        Interaction::Ping => json!({ "kind": "ping" }),
        Interaction::Other => json!({ "kind": "other" }),
        Interaction::Unreadable => json!({ "kind": "unreadable" }),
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
        Interaction::Completing(typed) => json!({
            "kind": "completing",
            "name": typed.name(),
            "focused": typed.focused(),
            "typed": typed.typed(),
            "place": typed.place(),
            "user": typed.user(),
            "reply": typed.reply().vendor().name(),
            "workspace": typed.workspace(),
            "parent": typed.parent(),
            "roles": typed.roles(),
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

/// Where the answer to the first of `read` goes.
fn first_reply(read: &[Interaction]) -> &Reply {
    match read.first() {
        Some(Interaction::Command(command)) => command.reply(),
        Some(Interaction::Press(press)) => press.reply(),
        Some(Interaction::Completing(typed)) => typed.reply(),
        other => panic!("{other:?} has no reply"),
    }
}

/// A `reply/` case's answer.
pub(crate) fn replying(input: Json) -> Json {
    let mut delivered: Delivered = serde_json::from_value(input).unwrap();
    let (_, read) = match received(&delivered) {
        Ok(received) => received,
        Err(expected) => return expected,
    };
    let reply = first_reply(&read);
    let target = match target(delivered.target.take().unwrap()) {
        Ok(target) => target,
        Err(error) => return refused(&error),
    };
    let buttons = match delivered
        .buttons
        .iter()
        .map(button)
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(buttons) => buttons,
        Err(error) => return refused(&error),
    };
    let seen = seen(delivered.seen.as_deref());
    let answer = match (&delivered.markdown, &delivered.parts) {
        (Some(markdown), None) => target.answer_with(reply, markdown, seen, &buttons),
        (None, Some(parts)) => target.answer_written_with(reply, &lines(parts), seen, &buttons),
        _ => panic!("an answer is of markdown or of parts already written"),
    };
    match answer {
        Ok(requests) => json!({ "ok": requests.iter().map(written).collect::<Vec<_>>() }),
        Err(error) => refused(&error),
    }
}

/// `input` with `call` and each of `keys` taken out, read as a delivery,
/// and what was taken out, by name.
fn delivered_with(input: &Json, keys: &[&str]) -> (Delivered, serde_json::Map<String, Json>) {
    let mut rest = input.as_object().unwrap().clone();
    rest.remove("call");
    let taken = keys
        .iter()
        .filter_map(|key| Some(((*key).to_owned(), rest.remove(*key)?)))
        .collect();
    (serde_json::from_value(Json::Object(rest)).unwrap(), taken)
}

/// Choices as a vector writes them, each `[name, value]`.
fn choices(written: &Json) -> Vec<(String, String)> {
    serde_json::from_value(written.clone()).unwrap()
}

/// The member typing that `read` begins with.
fn typing(read: &[Interaction]) -> &Completing {
    match read.first() {
        Some(Interaction::Completing(typed)) => typed,
        other => panic!("{other:?} is no member typing"),
    }
}

/// A `call/` case of `callback`.
fn calling_back(input: &Json) -> Json {
    let (mut delivered, taken) = delivered_with(input, &["callback"]);
    let (_, read) = match received(&delivered) {
        Ok(received) => received,
        Err(expected) => return expected,
    };
    let target = match target(delivered.target.take().unwrap()) {
        Ok(target) => target,
        Err(error) => return refused(&error),
    };
    let asked = &taken["callback"];
    let offered: Vec<(String, String)> = asked.get("choices").map(choices).unwrap_or_default();
    let offered: Vec<(&str, &str)> = offered
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let callback = match asked.get("defer") {
        Some(seen_as) => Callback::Defer(seen(seen_as.as_str())),
        None => Callback::Choices(typing(&read), &offered),
    };
    outcome(
        target
            .callback(first_reply(&read), callback)
            .map(|request| written(&request)),
    )
}

/// A `call/` case of `completed`.
fn completing(input: &Json) -> Json {
    let (delivered, taken) = delivered_with(input, &["choices"]);
    let (inbox, read) = match received(&delivered) {
        Ok(received) => received,
        Err(expected) => return expected,
    };
    let offered = choices(&taken["choices"]);
    let offered: Vec<(&str, &str)> = offered
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    outcome(
        inbox
            .completed(typing(&read), &offered)
            .map(|body| json!(body)),
    )
}

/// A `call/` case of `at_once`.
fn at_once(input: &Json) -> Json {
    let (delivered, _) = delivered_with(input, &[]);
    let (inbox, read) = match received(&delivered) {
        Ok(received) => received,
        Err(expected) => return expected,
    };
    let markdown = delivered.markdown.as_deref().unwrap();
    let seen = seen(delivered.seen.as_deref());
    let answer = || -> Result<Json, Error> {
        let buttons = delivered
            .buttons
            .iter()
            .map(button)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(json!(inbox.at_once(&read, markdown, seen, &buttons)?))
    };
    outcome(answer())
}

/// A `call/` case of `refusal`.
fn refusing(input: &Json) -> Json {
    let (delivered, taken) = delivered_with(input, &["code", "message"]);
    let (inbox, read) = match received(&delivered) {
        Ok(received) => received,
        Err(expected) => return expected,
    };
    let text = |key: &str| taken[key].as_str().unwrap().to_owned();
    json!({ "ok": inbox.refusal(&read, &text("code"), &text("message")) })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sync {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    since: Option<String>,
    wait_ms: u64,
    messages: Option<usize>,
    #[serde(default)]
    as_asked: bool,
}

/// The sync that begins at `since`, the first where it names none.
fn begun(since: Option<&str>) -> Syncing {
    since
        .map(Cursor::new)
        .map_or_else(Syncing::new, |since| Syncing::new().since(since))
}

/// A `call/` case of `sync`, or of `sync_joined` where `joined` says so.
fn syncing(input: &Json, joined: bool) -> Json {
    let asked = Sync::deserialize(input).unwrap();
    let (begun, wait) = (
        begun(asked.since.as_deref()),
        Duration::from_millis(asked.wait_ms),
    );
    let mut syncing = if asked.as_asked {
        begun.wait_as_asked(wait)
    } else {
        begun.wait(wait)
    };
    if let Some(messages) = asked.messages {
        syncing = syncing.messages(messages);
    }
    outcome(
        target(asked.target)
            .and_then(|target| {
                if joined {
                    target.sync_joined(&syncing)
                } else {
                    target.sync(&syncing)
                }
            })
            .map(|request| written(&request)),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SyncRead {
    #[serde(rename = "call")]
    _call: String,
    inbox: Taking,
    room: Option<String>,
    since: Option<String>,
    body: String,
}

/// A `call/` case of `read_sync`, which names its room, or of
/// `read_joined`, which names none.
fn reading_sync(input: &Json) -> Json {
    let asked = SyncRead::deserialize(input).unwrap();
    let since = begun(asked.since.as_deref());
    let body = asked.body.as_bytes();
    outcome(
        inbox(&asked.inbox)
            .and_then(|inbox| match &asked.room {
                Some(room) => inbox.read_sync(room, &since, body),
                None => inbox.read_joined(&since, body),
            })
            .map(|synced| {
                let read: Vec<Json> = synced.interactions().iter().map(shown).collect();
                json!({ "interactions": read, "next": synced.next().as_str() })
            }),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    room: String,
    event: String,
    thread: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    text: String,
    html: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerWritten {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    reply: Kept,
    parts: Vec<Line>,
    seen: Option<String>,
    #[serde(default)]
    buttons: Vec<Pressed>,
    keys: Option<Vec<String>>,
}

/// The messages already written that `parts` names.
fn lines(parts: &[Line]) -> Vec<Written<'_>> {
    parts
        .iter()
        .map(|part| {
            let line = Written::new(&part.text);
            part.html
                .as_deref()
                .map_or(line, |html| line.with_html(html))
        })
        .collect()
}

/// The reply `kept` names.
fn kept(kept: &Kept) -> Result<Reply, Error> {
    Reply::kept(&kept.room, &kept.event, kept.thread.as_deref())
}

/// A `call/` case of `answer_written`.
fn answering_written(input: &Json) -> Json {
    let asked = AnswerWritten::deserialize(input).unwrap();
    let parts = lines(&asked.parts);
    let seen = seen(asked.seen.as_deref());
    let answer = || -> Result<Json, Error> {
        let reply = kept(&asked.reply)?;
        let buttons = asked
            .buttons
            .iter()
            .map(button)
            .collect::<Result<Vec<_>, _>>()?;
        let target = target(asked.target)?;
        let requests = match &asked.keys {
            None => target.answer_written_with(&reply, &parts, seen, &buttons)?,
            Some(keys) => {
                assert_eq!(keys.len(), parts.len(), "each part has a key");
                let keys: Vec<IdempotencyKey> = keys
                    .iter()
                    .map(|key| IdempotencyKey::new(key).unwrap())
                    .collect();
                let keyed: Vec<_> = parts.iter().copied().zip(&keys).collect();
                target.answer_written_keyed(&reply, &keyed, seen, &buttons)?
            }
        };
        Ok(json!(requests.iter().map(written).collect::<Vec<_>>()))
    };
    outcome(answer())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replied {
    reply: Kept,
    answer: String,
    user: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    inbox: Taking,
    since: Option<String>,
    body: Option<String>,
    kept: Option<Replied>,
    status: Option<u16>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    answer: Option<String>,
    own: Option<String>,
}

/// What the command a case names may press: the first that its sync gives,
/// as `inbox` reads it, or the one it kept.
fn replied(inbox: &Inbox, asked: &Asked) -> Result<Pressing, Error> {
    if let Some(replied) = &asked.kept {
        return Pressing::kept(&kept(&replied.reply)?, &replied.answer, &replied.user);
    }
    let body = asked.body.as_deref().expect("a case names a sync's answer");
    let synced = inbox.read_joined(&begun(asked.since.as_deref()), body.as_bytes())?;
    match synced.interactions().first() {
        Some(Interaction::Command(command)) => Pressing::of(command),
        _ => panic!("the sync gives no command first"),
    }
}

/// A `call/` case of `pressed_answer`, or of `read_press` where it names
/// a `status`.
fn pressing(input: &Json) -> Json {
    let asked = Asked::deserialize(input).unwrap();
    let read = || -> Result<Json, Error> {
        let inbox = inbox(&asked.inbox)?;
        let pressing = replied(&inbox, &asked)?;
        let target = target(asked.target)?;
        let Some(status) = asked.status else {
            return Ok(written(&target.pressed_answer(&pressing)?));
        };
        let found = response(status, asked.headers, asked.answer);
        let press = match &asked.own {
            Some(own) => target.read_pressed(own, &pressing, &found)?,
            None => inbox.read_press(&target, &pressing, &found)?,
        };
        let Some(press) = press else {
            return Ok(Json::Null);
        };
        let done = [Written::new("Done")];
        let answer = target.answer_written(press.reply(), &done, Seen::Everyone)?;
        let relates = written(&answer[0])["body"]["m.relates_to"].clone();
        Ok(json!({ "press": shown(&Interaction::Press(press)), "relates": relates }))
    };
    outcome(read())
}

/// The answer to the call `name` asked with `input`, where it is one this
/// module answers.
pub(crate) fn call(name: &str, input: &Json) -> Option<Json> {
    match name {
        "callback" => Some(calling_back(input)),
        "at_once" => Some(at_once(input)),
        "completed" => Some(completing(input)),
        "refusal" => Some(refusing(input)),
        "sync" => Some(syncing(input, false)),
        "sync_joined" => Some(syncing(input, true)),
        "read_sync" | "read_joined" => Some(reading_sync(input)),
        "answer_written" => Some(answering_written(input)),
        "pressed_answer" | "read_press" => Some(pressing(input)),
        _ => None,
    }
}
