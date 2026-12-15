//! The `answer/<vendor>/…`, `act/<vendor>/…` and `done/<vendor>/…` cases,
//! as the head of `vectors.rs` says them, and an error as every case
//! expects it. An `answer/` case's `ok` names `thread` beside `id` and
//! `permalink`: the thread the message is in, apart from the channel it
//! was posted to, `null` where there is none.
//!
//! An `act/` case's `input` may name `thread`, the thread the message is
//! in or opened, as the vendor gave it, and for `edit` `edit_key`, the key
//! the edit is sent under.
//!
//! The calls that act on a message, each a case under `call/<vendor>/…`
//! named by its file's first word:
//!
//! - `crosspost`: `input` is `{ "call", "target", "message" }`, and
//!   `expect` the request that crossposts it.
//! - `thread`: `input` is `{ "call", "target", "act", "message" }`, with
//!   `thread` as an `act/` case has it, the act `open_thread`, `rename`,
//!   `archive` or `lock`, and `name` for `open_thread` and `rename`;
//!   `expect` is `{ "ok": [<request>…] }`, the requests in order, one but
//!   for `lock`'s two. Or `{ "call", "target", "act": "open_thread",
//!   "message", "status", "headers", "body" }`, the answer to the request
//!   that opened it, and `expect` `{ "ok": { "id", "thread" } }`.

use lunarlight_chat::{Act, Error, Posted, Target};
use lunarlight_http::IdempotencyKey;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::common::{Aimed, Said, post, response, target, written};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answered {
    target: Aimed,
    status: u16,
    headers: Vec<(String, String)>,
    body: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Acting {
    target: Aimed,
    act: String,
    message: String,
    thread: Option<String>,
    post: Option<Said>,
    #[serde(default)]
    index: usize,
    edit_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Threading {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    act: Option<String>,
    message: String,
    thread: Option<String>,
    name: Option<String>,
    status: Option<u16>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Done {
    target: Aimed,
    act: String,
    status: u16,
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// The act `name` names.
fn act(name: &str) -> Act {
    Act::ALL
        .into_iter()
        .find(|act| act.name() == name)
        .unwrap_or_else(|| panic!("no act {name}"))
}

/// An `answer/` case's answer.
pub(crate) fn answering(input: Json) -> Result<Json, Error> {
    let input: Answered = serde_json::from_value(input).unwrap();
    let target = target(input.target)?;
    let posted = target.read(&response(input.status, input.headers, input.body))?;
    Ok(json!({
        "id": posted.id(),
        "permalink": posted.permalink(),
        "thread": posted.thread(),
    }))
}

/// An `act/` case's answer.
pub(crate) fn acting(input: Json) -> Result<Json, Error> {
    let input: Acting = serde_json::from_value(input).unwrap();
    let target = target(input.target)?;
    let message = message(&target, &input.message, input.thread.as_deref())?;
    let request = match act(&input.act) {
        Act::Edit => {
            let said = input.post.expect("an edit names the post");
            let thread = target.cut(&post(&said)?)?;
            match &input.edit_key {
                Some(key) => {
                    let key = IdempotencyKey::new(key).unwrap();
                    target.edit_keyed(&thread, input.index, &message, &key)?
                }
                None => target.edit(&thread, input.index, &message)?,
            }
        }
        Act::Delete => target.delete(&message)?,
        Act::Pin => target.pin(&message)?,
        Act::Unpin => target.unpin(&message)?,
        other => panic!("no act {other:?}"),
    };
    Ok(written(&request))
}

/// The message `id` of `target`'s vendor, in `thread` where it names one.
fn message(target: &Target, id: &str, thread: Option<&str>) -> Result<Posted, Error> {
    match thread {
        Some(thread) => Posted::kept_in_thread(target.vendor(), id, thread),
        None => Posted::kept(target.vendor(), id),
    }
}

/// A `crosspost` or a `thread` call's answer.
fn threading(name: &str, input: &Json) -> Result<Json, Error> {
    let input = Threading::deserialize(input).unwrap();
    let target = target(input.target)?;
    let message = message(&target, &input.message, input.thread.as_deref())?;
    if name == "crosspost" {
        return Ok(written(&target.crosspost(&message)?));
    }
    let act = act(&input.act.expect("a thread call names its act"));
    if let Some(status) = input.status {
        let opened = target.read_opened(&message, &response(status, input.headers, input.body))?;
        return Ok(json!({ "id": opened.id(), "thread": opened.thread() }));
    }
    let named = || input.name.as_deref().expect("the act names the thread");
    let requests = match act {
        Act::OpenThread => vec![target.open_thread(&message, named())?],
        Act::Rename => vec![target.rename_thread(&message, named())?],
        Act::Archive => vec![target.archive_thread(&message)?],
        Act::Lock => target.lock_thread(&message)?,
        other => panic!("no act {other:?} on a thread"),
    };
    Ok(Json::Array(requests.iter().map(written).collect()))
}

/// A `done/` case's answer.
pub(crate) fn done(input: Json) -> Result<Json, Error> {
    let input: Done = serde_json::from_value(input).unwrap();
    let target = target(input.target)?;
    target.read_act(
        act(&input.act),
        &response(input.status, input.headers, input.body),
    )?;
    Ok(json!({}))
}

/// What a case expects of `answer`: `{ "ok": … }`, or the error.
pub(crate) fn outcome(answer: Result<Json, Error>) -> Json {
    match answer {
        Ok(answer) => json!({ "ok": answer }),
        Err(error) => refused(&error),
    }
}

/// An error as a vector expects it: its kind, and the places it names.
pub(crate) fn refused(error: &Error) -> Json {
    let mut expected = json!({ "error": error.kind() });
    if let Some(status) = error.status() {
        expected["status"] = json!(status);
    }
    if let Some(code) = error.code() {
        expected["code"] = json!(code);
    }
    if let Some(wait) = error.retry_after() {
        expected["wait_ms"] = json!(u64::try_from(wait.as_millis()).unwrap());
    }
    if let Some((count, most)) = error.sizes() {
        expected["count"] = json!(count);
        expected["most"] = json!(most);
    }
    if let Some(message) = error.message() {
        expected["message"] = json!(message.as_str());
    }
    if let Some(needed) = error.needed() {
        expected["needed"] = json!(needed);
    }
    if let Some(markdown) = error.markdown() {
        expected["markdown"] = json!(markdown.name());
    }
    expected
}

/// The answer to the call `name` asked with `input`, where it is one this
/// module answers.
pub(crate) fn call(name: &str, input: &Json) -> Option<Json> {
    match name {
        "crosspost" | "thread" => Some(outcome(threading(name, input))),
        _ => None,
    }
}
