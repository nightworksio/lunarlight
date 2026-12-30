//! The calls that ask what a place is before anything is posted there: who
//! may read it and who may do what in it. Each is a case under
//! `call/<vendor>/…` named by its file's first word. Its `input` is `{
//! "call", "target" }` with what is named below, and `expect` `{ "ok": [ …
//! ] }`, the requests that ask, in their order; or, with `answers`, each `{
//! "status", "headers", "body" }` in that order, `{ "ok": … }`, what is
//! said here to be read of them.
//!
//! - `viewers`: who may view a Discord channel of the server `guild`:
//!   `{ "owner", "everyone", "roles", "members", "onboards",
//!   "shown_on_joining", "roles_on_joining", "server_roles" }`, the owner
//!   and each role and member by its id, `server_roles` every role of the
//!   server, `@everyone` among them, in the order Discord lists them.
//! - `standing`: where the Discord bot `account` stands in the server
//!   `guild` at `now`, a time in RFC 3339: `{ "owner", "bits", "highest",
//!   "gives", "roles" }`, Discord's bits of what it holds across the
//!   server, in decimal, the position of its highest role, the ids of those
//!   of `roles`, each a role as Discord describes one, that it may give,
//!   and the ids of every role of the server, in the order Discord lists
//!   them, with `timed_out`, until when in RFC 3339, where a timeout holds
//!   the bot back at `now`.
//! - `power_levels`: what each may do in a Matrix room: `{ "powers",
//!   "needed", "may" }`, for each of `users` the level they have, or
//!   `creator`; for each of `acts` the level it takes; and for each of
//!   `users` those of `acts` they may do. An act is `send` or `set` with
//!   the event's type after a space, `invite`, `kick`, `ban`, `redact` or
//!   `ping_room`.
//! - `join_rules`: who may join a Matrix room: `{ "rule", "rooms",
//!   "other_conditions" }`.
//! - `history_visibility`: who may read what was said in a Matrix room: its
//!   name. This and `join_rules` name `room` where it is another room than
//!   the target's.
//! - `status_limits`: what a Mastodon server allows of a status: `{
//!   "characters", "url_length" }`.

use jiff::Timestamp;
use lunarlight_chat::{Account, Error, Power, PowerLevels, Role, RoomAct, Target};
use lunarlight_http::{Request, Response};
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

use crate::acting::outcome;
use crate::common::{Aimed, response, target, written};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    #[serde(rename = "call")]
    _call: String,
    target: Aimed,
    account: Option<String>,
    guild: Option<String>,
    now: Option<String>,
    room: Option<String>,
    #[serde(default)]
    roles: Vec<Json>,
    #[serde(default)]
    users: Vec<String>,
    #[serde(default)]
    acts: Vec<String>,
    answers: Option<Vec<Answer>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    status: u16,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// The requests of a call as a case expects them.
fn asking(requests: &[Request]) -> Json {
    json!(requests.iter().map(written).collect::<Vec<_>>())
}

/// The answers a case names, as many as its call asks for.
fn answers<const N: usize>(answers: Vec<Answer>) -> [Response; N] {
    let read: Vec<Response> = answers
        .into_iter()
        .map(|answer| response(answer.status, answer.headers, answer.body))
        .collect();
    <[Response; N]>::try_from(read)
        .unwrap_or_else(|read| panic!("{} answers, and the call asks {N}", read.len()))
}

/// The ids of `roles`.
fn ids<'r>(roles: impl IntoIterator<Item = &'r Role>) -> Vec<&'r str> {
    roles.into_iter().map(Role::id).collect()
}

/// A `viewers` call's answer.
fn viewers(input: Asked) -> Result<Json, Error> {
    let target = target(input.target)?;
    let guild = input.guild.expect("viewers name their server");
    let Some(told) = input.answers else {
        return Ok(asking(&target.viewers(&guild)?));
    };
    let told: [Response; 3] = answers(told);
    let read = target.read_viewers(&guild, told.each_ref())?;
    Ok(json!({
        "owner": read.owner(),
        "everyone": read.everyone(),
        "roles": ids(read.roles()),
        "members": read.members(),
        "onboards": read.onboards(),
        "shown_on_joining": read.shown_on_joining(),
        "roles_on_joining": ids(read.roles_on_joining()),
        "server_roles": ids(read.server_roles()),
    }))
}

/// The role `described` describes, as Discord answers one made.
fn role(target: &Target, described: &Json) -> Result<Role, Error> {
    let body = Some(described.to_string());
    target.read_role(&response(200, Vec::new(), body))
}

/// A `standing` call's answer.
fn standing(input: Asked) -> Result<Json, Error> {
    let target = target(input.target)?;
    let guild = input.guild.expect("a standing names its server");
    let account = input.account.expect("a standing names its account");
    let account = Account::kept(target.vendor(), &account)?;
    let Some(told) = input.answers else {
        return Ok(asking(&target.standing(&account, &guild)?));
    };
    let told: [Response; 2] = answers(told);
    let now: Timestamp = input
        .now
        .and_then(|now| now.parse().ok())
        .expect("a standing read names `now`");
    let read = target.read_standing(&account, &guild, told.each_ref(), now)?;
    let roles = input
        .roles
        .iter()
        .map(|described| role(&target, described))
        .collect::<Result<Vec<_>, _>>()?;
    let mut shown = json!({
        "owner": read.owner(),
        "bits": read.permissions().bits().to_string(),
        "highest": read.highest(),
        "gives": ids(roles.iter().filter(|role| read.gives(role))),
        "roles": ids(read.roles()),
    });
    if let Some(until) = read.timed_out() {
        shown["timed_out"] = json!(until.to_string());
    }
    Ok(shown)
}

/// The act `name` names.
fn act(name: &str) -> RoomAct<'_> {
    match name.split_once(' ') {
        Some(("send", event)) => RoomAct::Send(event),
        Some(("set", event)) => RoomAct::Set(event),
        _ => match name {
            "invite" => RoomAct::Invite,
            "kick" => RoomAct::Kick,
            "ban" => RoomAct::Ban,
            "redact" => RoomAct::Redact,
            "ping_room" => RoomAct::PingRoom,
            other => panic!("no act {other}"),
        },
    }
}

/// The power the member `user` has, as a case expects it.
fn power(levels: &PowerLevels, user: &str) -> Json {
    match levels.power(user) {
        Power::Level(level) => json!(level),
        Power::Creator => json!("creator"),
        other => panic!("{other:?} is no power a vector shows"),
    }
}

/// A `power_levels` call's answer.
fn power_levels(input: Asked) -> Result<Json, Error> {
    let target = target(input.target)?;
    let Some(told) = input.answers else {
        return Ok(asking(&target.power_levels()?));
    };
    let told: [Response; 2] = answers(told);
    let read = target.read_power_levels(told.each_ref())?;
    let users = input.users.iter();
    let powers: Map<String, Json> = users
        .clone()
        .map(|user| (user.clone(), power(&read, user)))
        .collect();
    let needed: Map<String, Json> = input
        .acts
        .iter()
        .map(|name| (name.clone(), json!(read.needed(act(name)))))
        .collect();
    let may: Map<String, Json> = users
        .map(|user| {
            let acts = input.acts.iter().filter(|name| read.may(user, act(name)));
            (user.clone(), json!(acts.collect::<Vec<_>>()))
        })
        .collect();
    Ok(json!({ "powers": powers, "needed": needed, "may": may }))
}

/// The target of a call, in the room it names where it names one.
fn placed(aimed: Aimed, room: Option<&str>) -> Result<Target, Error> {
    let target = target(aimed)?;
    match room {
        Some(room) => target.in_room(room),
        None => Ok(target),
    }
}

/// A `join_rules` call's answer.
fn join_rules(input: Asked) -> Result<Json, Error> {
    let target = placed(input.target, input.room.as_deref())?;
    let Some(told) = input.answers else {
        return Ok(asking(&[target.join_rules()?]));
    };
    let [told] = answers(told);
    let read = target.read_join_rules(&told)?;
    Ok(json!({
        "rule": read.rule().name(),
        "rooms": read.rooms(),
        "other_conditions": read.other_conditions(),
    }))
}

/// A `history_visibility` call's answer.
fn history_visibility(input: Asked) -> Result<Json, Error> {
    let target = placed(input.target, input.room.as_deref())?;
    let Some(told) = input.answers else {
        return Ok(asking(&[target.history_visibility()?]));
    };
    let [told] = answers(told);
    Ok(json!(target.read_history_visibility(&told)?.name()))
}

/// A `status_limits` call's answer.
fn status_limits(input: Asked) -> Result<Json, Error> {
    let target = target(input.target)?;
    let Some(told) = input.answers else {
        return Ok(asking(&[target.status_limits()?]));
    };
    let [told] = answers(told);
    let read = target.read_status_limits(&told)?;
    Ok(json!({ "characters": read.characters(), "url_length": read.url_length() }))
}

/// The answer to the call `name` asked with `input`, where it is one this
/// module answers.
pub(crate) fn call(name: &str, input: &Json) -> Option<Json> {
    let answer = match name {
        "viewers" => viewers,
        "standing" => standing,
        "power_levels" => power_levels,
        "join_rules" => join_rules,
        "history_visibility" => history_visibility,
        "status_limits" => status_limits,
        _ => return None,
    };
    Some(outcome(answer(Asked::deserialize(input).unwrap())))
}
