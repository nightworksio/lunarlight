//! The `post/<vendor>/…` cases, a post cut and each of its messages
//! written as a request, as the head of `vectors.rs` says them. A case may
//! also have `keys`, the key the caller chose for each message, in order,
//! each written with `Target::request_keyed`; a message past them is
//! written with `Target::request`. Each of `posted` is the id a message
//! was answered with, or `{ "id", "thread" }`, its id and the thread it is
//! in, or `null` where none was. Where the text was posted as itself, its
//! answer says why as `literal`, the Markdown refusal's name.
//!
//! A case may have `profile`, the post cut with `Target::cut_with`: the
//! vendor's own profile, `{ "bullet", "tasks", "rule", "emphasis",
//! "strong", "strike", "fences", "escape", "links", "html", "sigils" }`,
//! with each that is given set. `tasks` is `{ "done", "todo" }`; `fences`
//! is `none`, `bare` or `labelled`; `escape`, `backslash`, `entities` or
//! `neutral`, and `links`, `bracketed`, `piped`, `spelled` or `shown`,
//! start the profile from `Profile::new` with the vendor's other one of
//! the two; `html` writes HTML beside the body; `sigils` are the only ones
//! broken.
//!
//! A case may have `thread_name`, the name the forum post the thread
//! opens is given with `Thread::named`, in place of the post's title.
//!
//! The call answered here:
//!
//! - `json`: `input` is `{ "call", "target", "json" }`, `json` the text of a
//!   body the caller wrote, and `expect` the request that sends it, as a
//!   `post/` case writes one, but its `body` the text as it is sent, byte
//!   for byte, and no JSON value.

use lunarlight_chat::{Error, Payload, Posted, Thread, Vendor};
use lunarlight_http::IdempotencyKey;
use lunarlight_markdown::chat::{Escape, Fences, Links, Profile};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::acting::outcome;
use crate::common::{Aimed, Said, post, target, written};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Posting {
    target: Aimed,
    post: Said,
    #[serde(default)]
    posted: Vec<Option<Answered>>,
    #[serde(default)]
    keys: Vec<String>,
    profile: Option<Styled>,
    thread_name: Option<String>,
}

/// The profile a `post/` case cuts its post with, starting from the
/// vendor's own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Styled {
    bullet: Option<String>,
    tasks: Option<Tasks>,
    rule: Option<String>,
    emphasis: Option<String>,
    strong: Option<String>,
    strike: Option<String>,
    fences: Option<Fencing>,
    escape: Option<Escaping>,
    links: Option<Linking>,
    #[serde(default)]
    html: bool,
    sigils: Option<Vec<char>>,
}

/// A task's marks, done and to do.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tasks {
    done: String,
    todo: String,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Fencing {
    None,
    Bare,
    Labelled,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Escaping {
    Backslash,
    Entities,
    Neutral,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Linking {
    Bracketed,
    Piped,
    Spelled,
    Shown,
}

impl Styled {
    /// The profile it describes for `vendor`.
    fn profile(&self, vendor: Vendor) -> Profile<'_> {
        let own = vendor.profile();
        let escape = self.escape.map(|escape| match escape {
            Escaping::Backslash => Escape::Backslash,
            Escaping::Entities => Escape::Entities,
            Escaping::Neutral => Escape::Neutral,
        });
        let links = self.links.map(|links| match links {
            Linking::Bracketed => Links::Bracketed,
            Linking::Piped => Links::Piped,
            Linking::Spelled => Links::Spelled,
            Linking::Shown => Links::Shown,
        });
        let mut profile = if escape.is_some() || links.is_some() {
            Profile::new(escape.unwrap_or(own.escape()), links.unwrap_or(own.links()))
        } else {
            own
        };
        if let Some(bullet) = &self.bullet {
            profile = profile.bullet(bullet);
        }
        if let Some(tasks) = &self.tasks {
            profile = profile.tasks(&tasks.done, &tasks.todo);
        }
        if let Some(rule) = &self.rule {
            profile = profile.rule(rule);
        }
        if let Some(mark) = &self.emphasis {
            profile = profile.emphasis(mark);
        }
        if let Some(mark) = &self.strong {
            profile = profile.strong(mark);
        }
        if let Some(mark) = &self.strike {
            profile = profile.strike(mark);
        }
        if let Some(fences) = self.fences {
            profile = profile.fences(match fences {
                Fencing::None => Fences::None,
                Fencing::Bare => Fences::Bare,
                Fencing::Labelled => Fences::Labelled,
            });
        }
        if self.html {
            profile = profile.html();
        }
        if let Some(sigils) = &self.sigils {
            profile = profile.sigils(sigils);
        }
        profile
    }
}

/// The answer a message of a `post/` case was given: its id, or its id and
/// the thread it is in.
#[derive(Deserialize)]
#[serde(untagged)]
enum Answered {
    Id(String),
    InThread(InThread),
}

/// A message's id and the thread it is in.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InThread {
    id: String,
    thread: String,
}

/// A `post/` case's answer.
pub(crate) fn posting(input: Json) -> Result<Json, Error> {
    let input: Posting = serde_json::from_value(input).unwrap();
    let target = target(input.target)?;
    let post = post(&input.post)?;
    let vendor = target.vendor();
    let thread: Thread = match &input.profile {
        Some(styled) => target.cut_with(&post, &styled.profile(vendor))?,
        None => target.cut(&post)?,
    };
    let thread = match &input.thread_name {
        Some(name) => thread.named(name)?,
        None => thread,
    };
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
        match input.posted.get(index) {
            Some(Some(Answered::Id(id))) => posted.push(Posted::kept(vendor, id)?),
            Some(Some(Answered::InThread(InThread { id, thread }))) => {
                posted.push(Posted::kept_in_thread(vendor, id, thread)?);
            }
            Some(None) | None => {}
        }
    }
    let mut answer = json!({ "title": thread.title(), "requests": requests });
    if let Some(why) = thread.literal() {
        answer["literal"] = json!(why.name());
    }
    Ok(answer)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    json: String,
}

/// A `json` call's answer.
fn json_body(input: &Json) -> Result<Json, Error> {
    let input = Written::deserialize(input).unwrap();
    let target = target(input.target)?;
    let request = target.request_json(&Payload::written(input.json)?)?;
    let mut shown = written(&request);
    shown["body"] = json!(String::from_utf8(request.body).unwrap());
    Ok(shown)
}

/// The answer to the call `name` asked with `input`, where it is one this
/// module answers.
pub(crate) fn call(name: &str, input: &Json) -> Option<Json> {
    (name == "json").then(|| outcome(json_body(input)))
}
