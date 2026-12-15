//! The `whoami/<vendor>/…`, `history/<vendor>/…` and `pins/<vendor>/…`
//! cases, as the head of `vectors.rs` says them.
//!
//! No call is answered here yet: [`call`] answers none, and a call this
//! module answers has its `input` and what it expects written here.

use lunarlight_chat::{Account, Cursor, Error, Pins, Posted, Vendor};
use serde::Deserialize;
use serde_json::{Value as Json, json};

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

/// The answer to the call `name` asked with `input`, where it is one this
/// module answers.
pub(crate) fn call(_name: &str, _input: &Json) -> Option<Json> {
    None
}
