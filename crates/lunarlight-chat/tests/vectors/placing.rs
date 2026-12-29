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
//!   "shown_on_joining", "roles_on_joining" }`, the owner and each role and
//!   member by its id.
//! - `standing`: where the Discord bot `account` stands in the server
//!   `guild` at `now`, a time in RFC 3339: `{ "owner", "bits", "highest",
//!   "gives" }`, Discord's bits of what it holds across the server, in
//!   decimal, the position of its highest role, and the ids of those of
//!   `roles`, each a role as Discord describes one, that it may give.

use jiff::Timestamp;
use lunarlight_chat::{Account, Error, Role, Target};
use lunarlight_http::{Request, Response};
use serde::Deserialize;
use serde_json::{Value as Json, json};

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
    #[serde(default)]
    roles: Vec<Json>,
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
    Ok(json!({
        "owner": read.owner(),
        "bits": read.permissions().bits().to_string(),
        "highest": read.highest(),
        "gives": ids(roles.iter().filter(|role| read.gives(role))),
    }))
}

/// The answer to the call `name` asked with `input`, where it is one this
/// module answers.
pub(crate) fn call(name: &str, input: &Json) -> Option<Json> {
    let answer = match name {
        "viewers" => viewers,
        "standing" => standing,
        _ => return None,
    };
    Some(outcome(answer(Asked::deserialize(input).unwrap())))
}
