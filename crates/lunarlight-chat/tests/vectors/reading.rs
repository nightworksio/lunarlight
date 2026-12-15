//! The `whoami/<vendor>/…`, `history/<vendor>/…` and `pins/<vendor>/…`
//! cases, as the head of `vectors.rs` says them, each message a
//! `history/` case finds naming also `route`, the route its marker is
//! written beside, `null` where there is none; and the calls that read a
//! message back, each a case under `call/<vendor>/…` named by its file's
//! first word:
//!
//! - `permalink`: `input` is `{ "call", "target", "message" }`, the id
//!   the vendor gave the message, and `expect` the request for its link;
//!   or `{ "call", "target", "status", "headers", "body" }`, its answer,
//!   and `expect` `{ "ok": { "permalink" } }`.

use lunarlight_chat::{Account, Cursor, Error, Pins, Posted, Vendor};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::acting::outcome;
use crate::common::{Aimed, response, target, written};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asking {
    target: Aimed,
    account: Option<String>,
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
    Ok(json!({ "account": account.id() }))
}

/// A `history/` case's answer.
pub(crate) fn history(input: Json) -> Result<Json, Error> {
    let input: Asking = serde_json::from_value(input).unwrap();
    let target = target(input.target)?;
    let account = Account::kept(
        target.vendor(),
        &input.account.expect("a history names its account"),
    )?;
    let Some(status) = input.status else {
        let cursor = input.cursor.as_deref().map(Cursor::new);
        return Ok(written(&target.history(&account, cursor.as_ref())?));
    };
    let page = target.read_history(&account, &response(status, input.headers, input.body))?;
    let found: Vec<Json> = page
        .found()
        .iter()
        .map(|found| {
            json!({
                "id": found.posted().id(),
                "permalink": found.posted().permalink(),
                "marker": found.marker(),
                "route": found.route(),
                "pinned": found.pinned(),
                "replies_to": found.replies_to(),
            })
        })
        .collect();
    Ok(json!({ "found": found, "next": page.next().map(Cursor::as_str) }))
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

/// The answer to the call `name` asked with `input`, where it is one this
/// module answers.
pub(crate) fn call(name: &str, input: &Json) -> Option<Json> {
    match name {
        "permalink" => Some(outcome(permalink(input))),
        _ => None,
    }
}
