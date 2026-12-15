//! The `post/<vendor>/…` cases, a post cut and each of its messages
//! written as a request, as the head of `vectors.rs` says them. A case may
//! also have `keys`, the key the caller chose for each message, in order,
//! each written with `Target::request_keyed`; a message past them is
//! written with `Target::request`. Where the text was posted as itself, its
//! answer says why as `literal`, the Markdown refusal's name.
//!
//! No call is answered here yet: [`call`] answers none, and a call this
//! module answers has its `input` and what it expects written here.

use lunarlight_chat::{Error, Posted, Thread};
use lunarlight_http::IdempotencyKey;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::common::{Aimed, Said, post, target, written};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Posting {
    target: Aimed,
    post: Said,
    #[serde(default)]
    posted: Vec<Option<String>>,
    #[serde(default)]
    keys: Vec<String>,
}

/// A `post/` case's answer.
pub(crate) fn posting(input: Json) -> Result<Json, Error> {
    let input: Posting = serde_json::from_value(input).unwrap();
    let target = target(input.target)?;
    let post = post(&input.post)?;
    let thread: Thread = target.cut(&post)?;
    let vendor = target.vendor();
    let mut posted = Vec::new();
    let mut requests = Vec::new();
    for index in 0..thread.len() {
        let request = match input.keys.get(index) {
            Some(key) => {
                let key = IdempotencyKey::new(key).unwrap();
                target.request_keyed(&thread, index, &posted, &key)?
            }
            None => target.request(&thread, index, &posted)?,
        };
        requests.push(written(&request));
        if let Some(Some(id)) = input.posted.get(index) {
            posted.push(Posted::kept(vendor, id)?);
        }
    }
    let mut answer = json!({ "title": thread.title(), "requests": requests });
    if let Some(why) = thread.literal() {
        answer["literal"] = json!(why.name());
    }
    Ok(answer)
}

/// The answer to the call `name` asked with `input`, where it is one this
/// module answers.
pub(crate) fn call(_name: &str, _input: &Json) -> Option<Json> {
    None
}
