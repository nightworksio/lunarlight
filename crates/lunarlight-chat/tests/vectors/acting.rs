//! The `answer/<vendor>/…`, `act/<vendor>/…` and `done/<vendor>/…` cases,
//! as the head of `vectors.rs` says them, and an error as every case
//! expects it. An `answer/` case's `ok` names `thread` beside `id` and
//! `permalink`: the thread the message is in, apart from the channel it
//! was posted to, `null` where there is none, and `channel`, the channel
//! Slack answered with by its id, where it did, and `unusual_id`, the id a
//! Mastodon server gave in a shape of its own, where it did.
//!
//! An `act/` case's `input` may name `thread`, the thread the message is
//! in or opened, as the vendor gave it, for `edit` `edit_key`, the key
//! the edit is sent under, and for `delete` `delete_key`, the key the
//! deletion is sent under.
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
//! - `commands`: `input` is `{ "call", "target", "application",
//!   "commands" }`, with `guild` where they are registered in one server,
//!   each command `{ "name", "description" }` with `options`, each `{
//!   "takes", "name", "description" }` with `required` and
//!   `autocomplete`, and `subcommands`, each a command, which may be left
//!   out; `expect` is the request that registers them. Or `{ "call",
//!   "target", "status", "headers", "body" }`, its answer, and `expect`
//!   `{ "ok": {} }` where they are registered.
//! - `role`: `input` is `{ "call", "target", "act", "guild" }`, the act
//!   `give` or `take` with `user` and `role`, `list`, or `create` with
//!   `name`, perhaps with the `reason` it is done for, and `expect` its
//!   request. Or with `status`, `headers` and
//!   `body`, its answer, and `expect` `{ "ok": {} }` for `give` and
//!   `take`, `{ "ok": { "roles" } }` for `list`, each `{ "id", "name",
//!   "permissions", "position", "mentionable", "managed" }`, its
//!   permissions as Discord writes their bits, and `{ "ok": <role> }` for
//!   `create`.
//! - `note`: `input` is `{ "call", "target", "message", "markdown",
//!   "noting" }`, with `thread` as an `act/` case has it, `key` where the
//!   note is sent under one, and `other`, a vendor, where the message is
//!   that vendor's; `noting` is `in_thread`, `in_thread_and_channel` or
//!   `quoting`, and `expect` the request that says the note. With
//!   `written` in place of `markdown`, the note is a line already in the
//!   vendor's markup, sent as it is written, with `html` the HTML beside
//!   it where it has any.
//! - `status`: `input` is `{ "call", "target", "text" }`, a Mastodon
//!   status already written, with `statuses` as the target has it, how the
//!   status is shown, whose warning may be `warning_written`, as it is;
//!   `replying_to`, the id of the status it replies to, in any shape a
//!   server gives; `key`, its
//!   `Idempotency-Key`; and `vouched`, whether the link it ends with is the
//!   caller's own. `expect` is the request that posts it, or, with `message`,
//!   the one that makes that status say it.

use lunarlight_chat::{
    Act, Choice, Error, Noting, Posted, Registered, Role, Target, Written, WrittenStatus,
};
use lunarlight_http::IdempotencyKey;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::common::{self, Aimed, Said, post, response, target, written};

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
    delete_key: Option<String>,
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
struct Noted {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    message: String,
    thread: Option<String>,
    markdown: Option<String>,
    written: Option<String>,
    html: Option<String>,
    noting: String,
    key: Option<String>,
    other: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Status {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    text: String,
    statuses: Option<common::Writing>,
    replying_to: Option<String>,
    key: Option<String>,
    #[serde(default)]
    vouched: bool,
    message: Option<String>,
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
    let mut read = json!({
        "id": posted.id(),
        "permalink": posted.permalink(),
        "thread": posted.thread(),
    });
    if let Some(channel) = posted.channel() {
        read["channel"] = json!(channel);
    }
    if let Some(unusual) = posted.unusual_id() {
        read["unusual_id"] = json!(unusual);
    }
    Ok(read)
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
        Act::Delete => match &input.delete_key {
            Some(key) => target.delete_keyed(&message, &IdempotencyKey::new(key).unwrap())?,
            None => target.delete(&message)?,
        },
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registering {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    application: Option<String>,
    guild: Option<String>,
    #[serde(default)]
    commands: Vec<Command>,
    status: Option<u16>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Command {
    name: String,
    description: String,
    #[serde(default)]
    options: Vec<Opted>,
    #[serde(default)]
    subcommands: Vec<Command>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opted {
    takes: String,
    name: String,
    description: String,
    #[serde(default)]
    required: bool,
    #[serde(default)]
    autocomplete: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Roling {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    act: String,
    guild: Option<String>,
    user: Option<String>,
    role: Option<String>,
    name: Option<String>,
    reason: Option<String>,
    status: Option<u16>,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// The command `command` names.
fn registered(command: &Command) -> Result<Registered, Error> {
    let mut registered = Registered::new(&command.name, &command.description)?;
    for opted in &command.options {
        let mut choice = match opted.takes.as_str() {
            "text" => Choice::text(&opted.name, &opted.description)?,
            "integer" => Choice::integer(&opted.name, &opted.description)?,
            "boolean" => Choice::boolean(&opted.name, &opted.description)?,
            other => panic!("no option takes {other}"),
        };
        if opted.required {
            choice = choice.required();
        }
        if opted.autocomplete {
            choice = choice.autocomplete()?;
        }
        registered = registered.option(choice)?;
    }
    for subcommand in &command.subcommands {
        registered = registered.subcommand(self::registered(subcommand)?)?;
    }
    Ok(registered)
}

/// A `commands` call's answer.
fn commands(input: &Json) -> Result<Json, Error> {
    let input = Registering::deserialize(input).unwrap();
    let target = target(input.target)?;
    if let Some(status) = input.status {
        target.read_done(&response(status, input.headers, input.body))?;
        return Ok(json!({}));
    }
    let commands = input
        .commands
        .iter()
        .map(registered)
        .collect::<Result<Vec<_>, _>>()?;
    let application = input
        .application
        .expect("a registration names its application");
    Ok(written(&target.register(
        &application,
        &commands,
        input.guild.as_deref(),
    )?))
}

/// `role` as a vector expects it.
fn role(role: &Role) -> Json {
    json!({
        "id": role.id(),
        "name": role.name(),
        "permissions": role.permissions().bits().to_string(),
        "position": role.position(),
        "mentionable": role.mentionable(),
        "managed": role.managed(),
    })
}

/// A `role` call's answer.
fn roling(input: &Json) -> Result<Json, Error> {
    let input = Roling::deserialize(input).unwrap();
    let target = target(input.target)?;
    let guild = || input.guild.as_deref().expect("the act names its server");
    let member = || {
        (
            input.user.as_deref().expect("the act names its member"),
            input.role.as_deref().expect("the act names its role"),
        )
    };
    if let Some(status) = input.status {
        let answer = response(status, input.headers, input.body);
        return Ok(match input.act.as_str() {
            "list" => {
                let roles: Vec<Json> = target.read_roles(&answer)?.iter().map(role).collect();
                json!({ "roles": roles })
            }
            "create" => role(&target.read_role(&answer)?),
            _ => {
                target.read_done(&answer)?;
                json!({})
            }
        });
    }
    let request = match input.act.as_str() {
        "give" => target.give_role(guild(), member().0, member().1)?,
        "take" => target.take_role(guild(), member().0, member().1)?,
        "list" => target.roles(guild())?,
        "create" => target.create_role(
            guild(),
            input.name.as_deref().expect("a role made is named"),
        )?,
        other => panic!("no role act {other}"),
    };
    let request = match &input.reason {
        Some(reason) => target.reasoned(request, reason)?,
        None => request,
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

/// A `note` call's request.
fn noting(input: &Json) -> Result<Json, Error> {
    let input = Noted::deserialize(input).unwrap();
    let target = target(input.target)?;
    let message = match &input.other {
        Some(vendor) => Posted::kept(common::vendor(vendor), &input.message)?,
        None => message(&target, &input.message, input.thread.as_deref())?,
    };
    let noting = Noting::ALL
        .into_iter()
        .find(|noting| noting.name() == input.noting)
        .unwrap_or_else(|| panic!("no noting {}", input.noting));
    let key = input
        .key
        .as_deref()
        .map(|key| IdempotencyKey::new(key).unwrap());
    let request = match (&input.markdown, &input.written) {
        (Some(markdown), None) => target.note(&message, markdown, noting, key.as_ref())?,
        (None, Some(line)) => {
            let line = Written::new(line);
            let line = input
                .html
                .as_deref()
                .map_or(line, |html| line.with_html(html));
            target.note_written(&message, line, noting, key.as_ref())?
        }
        _ => panic!("a note is of markdown or of a written line"),
    };
    Ok(written(&request))
}

/// A `status` call's request.
fn stating(input: &Json) -> Result<Json, Error> {
    let input = Status::deserialize(input).unwrap();
    let target = target(input.target)?;
    let shown = common::statuses(input.statuses)?;
    let kept = |id: &String| Posted::kept(target.vendor(), id);
    let before = input
        .replying_to
        .as_deref()
        .map(Posted::kept_unusual)
        .transpose()?;
    let mut status = WrittenStatus::new(&input.text, &shown);
    if let Some(before) = &before {
        status = status.replying_to(before);
    }
    if input.vouched {
        status = status.vouching_for_its_last_link();
    }
    let request = if let Some(message) = &input.message {
        target.status_rewritten(&kept(message)?, &status)?
    } else {
        let key = input
            .key
            .as_deref()
            .map(|key| IdempotencyKey::new(key).unwrap());
        target.status_written(&status, key.as_ref())?
    };
    Ok(written(&request))
}

/// The answer to the call `name` asked with `input`, where it is one this
/// module answers.
pub(crate) fn call(name: &str, input: &Json) -> Option<Json> {
    match name {
        "crosspost" | "thread" => Some(outcome(threading(name, input))),
        "commands" => Some(outcome(commands(input))),
        "role" => Some(outcome(roling(input))),
        "note" => Some(outcome(noting(input))),
        "status" => Some(outcome(stating(input))),
        _ => None,
    }
}
