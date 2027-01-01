//! The `whoami/<vendor>/…`, `history/<vendor>/…` and `pins/<vendor>/…`
//! cases, as the head of `vectors.rs` says them, a `whoami/` case's
//! account naming also `scopes`, those its token was granted, and
//! `enterprise_install`, whether its Slack app is installed across an
//! Enterprise Grid organization, each `null` where the vendor says
//! nothing, `locked`, whether a Mastodon account approves each follower,
//! where its server says, and `account` itself `null` for a Slack token of no bot; each
//! message a
//! `history/` case finds naming also `route`, the route its marker is
//! written beside, `crossposted`, whether it was published to the
//! channels that follow its own, each `null` where the vendor says
//! nothing, `system`, whether the vendor wrote it of what the account did,
//! and `thread`, the thread opened from it as `{ "id", "opened",
//! "archived", "locked" }`, `opened` in RFC 3339 or `null`, and `null`
//! where none was, and `app`, the Slack app that posted it, where the
//! message names one, or the Gotify application, and `linked`, the markers
//! the other links in a Mastodon status carry, where any does. A `history/` case's `input` may name `app`, the app
//! its account is of; and the calls that read a message back, each a case
//! under `call/<vendor>/…` named by its file's first word:
//!
//! - `permalink`: `input` is `{ "call", "target", "message" }`, the id
//!   the vendor gave the message, and `expect` the request for its link;
//!   or `{ "call", "target", "status", "headers", "body" }`, its answer,
//!   and `expect` `{ "ok": { "permalink" } }`.
//! - `app`: `input` is `{ "call", "target", "account" }`, and `expect` the
//!   request that asks which Slack app the bot `account` belongs to; or `{
//!   "call", "target", "account", "status", "headers", "body" }`, its
//!   answer, and `expect` `{ "ok": { "account", "app" } }`.
//! - `message`: `input` is `{ "call", "target", "message" }`, with
//!   `thread`, the Discord thread the message is in, where it is in one,
//!   and `expect` the request that reads it back; or `{ "call", "target",
//!   "account", "message", "status", "headers", "body" }`, its answer,
//!   and `expect` `{ "ok": { "found" } }`, the message as a `history/`
//!   case finds one, or `null` where it is gone or another's. The account
//!   is left out for a whole Gotify server.
//! - `replies`: `input` is `{ "call", "target", "account", "message" }`,
//!   with `cursor` where the page is a later one, and `expect` the request
//!   for a page of the replies in the message's thread; or `{ "call",
//!   "target", "account", "message", "status", "headers", "body" }`, its
//!   answer, and `expect` `{ "ok": { "found", "next" } }`, as a
//!   `history/` case expects a page.
//! - `pinned`: `input` is `{ "call", "target" }`, with `cursor` where the
//!   page is a later one, and `expect` the request for a page of the
//!   channel's pins; or `{ "call", "target", "account", "status",
//!   "headers", "body" }`, its answer, and `expect` `{ "ok": { "found",
//!   "next" } }`, as a `history/` case expects a page. With `guild`, the
//!   Discord server a forum is in, it asks for the forum's pinned posts,
//!   and their answer `expect`s `{ "ok": { "found" } }`.
//! - `conversation`: `input` is `{ "call", "target" }`, and `expect` the
//!   request that asks what the channel is; or `{ "call", "target",
//!   "status", "headers", "body" }`, its answer, and `expect` `{ "ok": {
//!   "private", "archived", "shared", "externally_shared",
//!   "pending_externally_shared", "org_shared" } }`.
//! - `guild`: `input` is `{ "call", "target" }`, and `expect` the request
//!   that asks which server a Discord bot's channel is in; or `{ "call",
//!   "target", "status", "headers", "body" }`, its answer, and `expect`
//!   `{ "ok": { "guild" } }`, the server's id, `null` where the channel is
//!   in none.
//! - `permissions`: `input` is `{ "call", "target", "account", "guild" }`,
//!   and `expect` `{ "ok": [ … ] }`, the three requests that ask what the
//!   Discord bot `account` may do in the target's channel of the server
//!   `guild`; with `now`, the time in RFC 3339 a timeout is held to, and
//!   `answers`, three `{ "status", "headers", "body" }` in
//!   their order, `expect` is `{ "ok": { "bits", "holds" } }`: Discord's
//!   bits of the permissions it holds there, written in decimal as
//!   Discord writes them, and the name of each permission
//!   [`Permission`](lunarlight_chat::Permission) names that it holds, in
//!   the order of `Permission::ALL`, with `timed_out`, until when in RFC
//!   3339, where a timeout holds the bot back at `now`.

use jiff::Timestamp;
use lunarlight_chat::{Account, Cursor, Error, Found, Page, Permission, Pins, Posted, Vendor};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::acting::outcome;
use crate::common::{Aimed, response, target, written};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asking {
    target: Aimed,
    account: Option<String>,
    app: Option<String>,
    cursor: Option<String>,
    status: Option<u16>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pinning {
    target: Aimed,
    pinned: Option<Vec<String>>,
    status: Option<u16>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// A `whoami/` case's answer.
pub(crate) fn whoami(input: Json) -> Result<Json, Error> {
    let input: Asking = serde_json::from_value(input).unwrap();
    let target = target(input.target)?;
    let Some(status) = input.status else {
        return Ok(written(&target.whoami()?));
    };
    let account = target.read_whoami(&response(status, input.headers, input.body))?;
    let mut shown = json!({
        "account": account.id(),
        "scopes": account.scopes(),
        "enterprise_install": account.enterprise_install(),
    });
    if let Some(locked) = account.locked() {
        shown["locked"] = json!(locked);
    }
    Ok(shown)
}

/// The account of `vendor` that names nobody: a whole Gotify server's, or
/// an ntfy topic's.
fn unnamed(vendor: Vendor) -> Account {
    match vendor {
        Vendor::Gotify => Account::of_server(),
        _ => Account::of_topic(),
    }
}

/// A `history/` case's answer.
pub(crate) fn history(input: Json) -> Result<Json, Error> {
    let input: Asking = serde_json::from_value(input).unwrap();
    let target = target(input.target)?;
    let account = match &input.account {
        Some(id) => Account::kept(target.vendor(), id)?,
        None => unnamed(target.vendor()),
    };
    let account = match &input.app {
        Some(app) => account.of_app(app)?,
        None => account,
    };
    let Some(status) = input.status else {
        let cursor = input.cursor.as_deref().map(Cursor::new);
        return Ok(written(&target.history(&account, cursor.as_ref())?));
    };
    let page = target.read_history(&account, &response(status, input.headers, input.body))?;
    Ok(paged(&page))
}

/// A page as a case expects it: `{ "found", "next" }`, and `truncated`
/// where the vendor held older messages back.
fn paged(page: &Page) -> Json {
    let found: Vec<Json> = page.found().iter().map(found).collect();
    let mut shown = json!({ "found": found, "next": page.next().map(Cursor::as_str) });
    if page.truncated() {
        shown["truncated"] = json!(true);
    }
    shown
}

/// A message found as a case expects it.
fn found(found: &Found) -> Json {
    let mut shown = json!({
        "id": found.posted().id(),
        "permalink": found.posted().permalink(),
        "marker": found.marker(),
        "route": found.route(),
        "pinned": found.pinned(),
        "replies_to": found.replies_to(),
        "crossposted": found.crossposted(),
        "system": found.system(),
        "thread": found.thread().map(|thread| json!({
            "id": thread.id(),
            "opened": thread.opened().map(|opened| opened.to_string()),
            "archived": thread.archived(),
            "locked": thread.locked(),
        })),
    });
    if !found.linked().is_empty() {
        shown["linked"] = json!(found.linked());
    }
    if let Some(app) = found.app() {
        shown["app"] = json!(app);
    }
    shown
}

/// A `pins/` case's answer.
pub(crate) fn pinning(input: Json) -> Result<Json, Error> {
    let input: Pinning = serde_json::from_value(input).unwrap();
    let target = target(input.target)?;
    if let Some(pinned) = input.pinned {
        let mut pins = Pins::default();
        for id in &pinned {
            pins = pins.with(&Posted::kept(Vendor::Matrix, id)?);
        }
        return Ok(written(&target.repin(&pins)?));
    }
    let Some(status) = input.status else {
        return Ok(written(&target.pins()?));
    };
    let pins = target.read_pins(&response(status, input.headers, input.body))?;
    Ok(json!({ "pinned": pins.events() }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Linking {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    message: Option<String>,
    status: Option<u16>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// A `permalink` call's answer.
fn permalink(input: &Json) -> Result<Json, Error> {
    let input = Linking::deserialize(input).unwrap();
    let target = target(input.target)?;
    let Some(status) = input.status else {
        let id = input.message.expect("a permalink names its message");
        return Ok(written(
            &target.permalink(&Posted::kept(target.vendor(), &id)?)?,
        ));
    };
    let link = target.read_permalink(&response(status, input.headers, input.body))?;
    Ok(json!({ "permalink": link }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Belonging {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    account: String,
    status: Option<u16>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// An `app` call's answer.
fn app(input: &Json) -> Result<Json, Error> {
    let input = Belonging::deserialize(input).unwrap();
    let target = target(input.target)?;
    let account = Account::kept(target.vendor(), &input.account)?;
    let Some(status) = input.status else {
        return Ok(written(&target.app(&account)?));
    };
    let read = target.read_app(&account, &response(status, input.headers, input.body))?;
    Ok(json!({ "account": read.id(), "app": read.app() }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Looking {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    account: Option<String>,
    message: String,
    thread: Option<String>,
    cursor: Option<String>,
    status: Option<u16>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// The message `id` of `vendor`, in the Discord thread `thread` where one
/// is named.
fn kept(vendor: Vendor, id: &str, thread: Option<&str>) -> Result<Posted, Error> {
    match thread {
        Some(thread) => Posted::kept_in_thread(vendor, id, thread),
        None => Posted::kept(vendor, id),
    }
}

/// A `message` call's answer.
fn message(input: &Json) -> Result<Json, Error> {
    let input = Looking::deserialize(input).unwrap();
    let target = target(input.target)?;
    let posted = kept(target.vendor(), &input.message, input.thread.as_deref())?;
    let Some(status) = input.status else {
        return Ok(written(&target.message(&posted)?));
    };
    let account = match &input.account {
        Some(id) => Account::kept(target.vendor(), id)?,
        None => unnamed(target.vendor()),
    };
    let read = target.read_message(
        &account,
        &posted,
        &response(status, input.headers, input.body),
    )?;
    Ok(json!({ "found": read.as_ref().map(found) }))
}

/// A `replies` call's answer.
fn replies(input: &Json) -> Result<Json, Error> {
    let input = Looking::deserialize(input).unwrap();
    let target = target(input.target)?;
    let posted = kept(target.vendor(), &input.message, input.thread.as_deref())?;
    let account = Account::kept(
        target.vendor(),
        input
            .account
            .as_deref()
            .expect("replies name their account"),
    )?;
    let Some(status) = input.status else {
        let cursor = input.cursor.as_deref().map(Cursor::new);
        return Ok(written(&target.replies(
            &account,
            &posted,
            cursor.as_ref(),
        )?));
    };
    let page = target.read_replies(
        &account,
        &posted,
        &response(status, input.headers, input.body),
    )?;
    Ok(paged(&page))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pinned {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    account: Option<String>,
    guild: Option<String>,
    cursor: Option<String>,
    status: Option<u16>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// A `pinned` call's answer.
fn pinned(input: &Json) -> Result<Json, Error> {
    let input = Pinned::deserialize(input).unwrap();
    let target = target(input.target)?;
    let Some(status) = input.status else {
        if let Some(guild) = &input.guild {
            return Ok(written(&target.pinned_posts(guild)?));
        }
        let cursor = input.cursor.as_deref().map(Cursor::new);
        return Ok(written(&target.pinned_messages(cursor.as_ref())?));
    };
    let account = Account::kept(
        target.vendor(),
        input
            .account
            .as_deref()
            .expect("pins read name their account"),
    )?;
    let answer = response(status, input.headers, input.body);
    if input.guild.is_some() {
        let posts: Vec<Json> = target
            .read_pinned_posts(&account, &answer)?
            .iter()
            .map(found)
            .collect();
        return Ok(json!({ "found": posts }));
    }
    Ok(paged(&target.read_pinned_messages(&account, &answer)?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    status: Option<u16>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// A `conversation` call's answer.
fn conversation(input: &Json) -> Result<Json, Error> {
    let input = Asked::deserialize(input).unwrap();
    let target = target(input.target)?;
    let Some(status) = input.status else {
        return Ok(written(&target.conversation()?));
    };
    let read = target.read_conversation(&response(status, input.headers, input.body))?;
    Ok(json!({
        "private": read.private(),
        "archived": read.archived(),
        "shared": read.shared(),
        "externally_shared": read.externally_shared(),
        "pending_externally_shared": read.pending_externally_shared(),
        "org_shared": read.org_shared(),
    }))
}

/// A `guild` call's answer.
fn guild(input: &Json) -> Result<Json, Error> {
    let input = Asked::deserialize(input).unwrap();
    let target = target(input.target)?;
    let Some(status) = input.status else {
        return Ok(written(&target.guild()?));
    };
    let read = target.read_guild(&response(status, input.headers, input.body))?;
    Ok(json!({ "guild": read }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Permitting {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    account: String,
    guild: String,
    now: Option<String>,
    answers: Option<[Answer; 3]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    status: u16,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// A `permissions` call's answer.
fn permissions(input: &Json) -> Result<Json, Error> {
    let input = Permitting::deserialize(input).unwrap();
    let target = target(input.target)?;
    let account = Account::kept(target.vendor(), &input.account)?;
    let Some(answers) = input.answers else {
        let asked: Vec<Json> = target
            .permissions(&account, &input.guild)?
            .iter()
            .map(written)
            .collect();
        return Ok(json!(asked));
    };
    let [channel, server, member] =
        answers.map(|answer| response(answer.status, answer.headers, answer.body));
    let now = input
        .now
        .as_deref()
        .and_then(|now| now.parse::<Timestamp>().ok())
        .unwrap_or_else(|| panic!("a read of permissions names `now`"));
    let held =
        target.read_permissions(&account, &input.guild, [&channel, &server, &member], now)?;
    let holds: Vec<&str> = Permission::ALL
        .into_iter()
        .filter(|permission| held.holds(*permission))
        .map(Permission::name)
        .collect();
    let mut shown = json!({ "bits": held.bits().to_string(), "holds": holds });
    if let Some(until) = held.timed_out() {
        shown["timed_out"] = json!(until.to_string());
    }
    Ok(shown)
}

/// The answer to the call `name` asked with `input`, where it is one this
/// module answers.
pub(crate) fn call(name: &str, input: &Json) -> Option<Json> {
    match name {
        "app" => Some(outcome(app(input))),
        "permalink" => Some(outcome(permalink(input))),
        "message" => Some(outcome(message(input))),
        "replies" => Some(outcome(replies(input))),
        "pinned" => Some(outcome(pinned(input))),
        "conversation" => Some(outcome(conversation(input))),
        "guild" => Some(outcome(guild(input))),
        "permissions" => Some(outcome(permissions(input))),
        _ => None,
    }
}
