//! The `answer/<vendor>/…`, `act/<vendor>/…` and `done/<vendor>/…` cases,
//! as the head of `vectors.rs` says them, and an error as every case
//! expects it. An `answer/` case's `ok` names `thread` beside `id` and
//! `permalink`: the thread the message is in, apart from the channel it
//! was posted to, `null` where there is none.
//!
//! No call is answered here yet: [`call`] answers none, and a call this
//! module answers has its `input` and what it expects written here.

use lunarlight_chat::{Act, Error, Posted};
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
    post: Option<Said>,
    #[serde(default)]
    index: usize,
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
    let message = Posted::kept(target.vendor(), &input.message)?;
    let request = match act(&input.act) {
        Act::Edit => {
            let said = input.post.expect("an edit names the post");
            let thread = target.cut(&post(&said)?)?;
            target.edit(&thread, input.index, &message)?
        }
        Act::Delete => target.delete(&message)?,
        Act::Pin => target.pin(&message)?,
        Act::Unpin => target.unpin(&message)?,
        other => panic!("no act {other:?}"),
    };
    Ok(written(&request))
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
pub(crate) fn call(_name: &str, _input: &Json) -> Option<Json> {
    None
}
