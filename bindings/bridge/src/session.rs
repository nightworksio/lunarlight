//! A cookie session's core: its id drawn from random bytes the host hands,
//! the key the store keeps it under, where it stands against its idle and
//! absolute limits, and the check that a request which changes something
//! came from the application's own pages.
//!
//! ```text
//! draw      random                                         → { "id": { "secret": 0 }, "key" }
//! key       { "presented": { "secret": n } } | { "written" } → { "key" }
//! standing  { "created", "seen", "now", "idle"?, "absolute"? } → { "standing", "left" }
//! check     { "origins", "method", "site", "origin", "form"? } → { "sent" }
//! ```
//!
//! `created`, `seen` and `now` are each an [`Instant`], read to its whole
//! second, and `idle`, `absolute` and `left` are seconds. A header the check reads is `null` where the
//! request carries none, its text where it carries one, and a list of its
//! values where it may carry more. `form` is the session's form token,
//! `expected`, and the one the request carried back, `presented` or
//! `null`, each a secret by its place: `{ "secret": n }`. A cookie's id
//! is a secret too, so neither crosses into the JSON.
//!
//! The id a draw answers is the cookie's value, a secret beside the
//! answer's JSON, which names it by its place, as [`Answer`] says: the host
//! writes it into the cookie and keeps the key. Each refusal is a [`Failure`] of the kind
//! of `lunarlight_session::Kind`, `cross_origin`, `form_token`, `bad_key`,
//! `bad_origin` or `unrandom`, and a request that cannot be read is one of
//! kind `request`.

use std::time::Duration;

use lunarlight_session::{Carried, CrossSite, Error, Form, Limits, SessionId, SessionKey};
use serde::Deserialize;
use serde_json::json;

use crate::failure::{Failure, Kinded, read, written};
use crate::given::never_null;
use crate::handed::Handed;
use crate::instant::Instant;
use crate::object::read_object;
use crate::secret::{Answer, Secret, whole};

/// A place among the secrets a call is handed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    secret: usize,
}

/// A key to work out or to read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Keyed {
    #[serde(default, deserialize_with = "never_null")]
    presented: Option<Place>,
    #[serde(default, deserialize_with = "never_null")]
    written: Option<String>,
}

/// A session to judge.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Judged {
    created: Instant,
    seen: Instant,
    now: Instant,
    #[serde(default, deserialize_with = "never_null")]
    idle: Option<u64>,
    #[serde(default, deserialize_with = "never_null")]
    absolute: Option<u64>,
}

/// A header as the check reads it.
#[derive(Deserialize)]
#[serde(untagged)]
enum Header {
    /// One value.
    One(String),
    /// Every value, in order.
    All(Vec<String>),
}

/// The form token a request carries back, beside its session's.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tokens {
    expected: Place,
    /// Null where the request carried none, which is refused.
    presented: Option<Place>,
}

/// A request to check.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Checked {
    origins: Vec<String>,
    method: String,
    /// Null where the request carries none, as each of these two.
    site: Option<Header>,
    origin: Option<Header>,
    #[serde(default, deserialize_with = "never_null")]
    form: Option<Tokens>,
}

impl Kinded for Error {
    fn kind(&self) -> &'static str {
        Error::kind(self)
    }
}

/// What a request carries of `header`, as the check reads it.
fn carried(header: Option<&Header>) -> Carried<'_> {
    match header {
        None => Carried::Absent,
        Some(Header::One(text)) => Carried::One(text),
        Some(Header::All(values)) => Carried::of(values.iter().map(String::as_str)),
    }
}

/// A new session's id drawn from `random`, and its key.
///
/// # Errors
///
/// A [`Failure`] of kind `unrandom` where the host handed fewer than 32
/// bytes.
pub fn draw(random: &[u8]) -> Result<Answer, Failure> {
    let id = SessionId::draw(&Handed::new(random)).map_err(|error| Failure::of(&error))?;
    Ok(Answer::of(
        &json!({ "id": { "secret": 0 }, "key": id.key().to_string() }),
        vec![Secret::new(id.expose().as_bytes(), None)],
    ))
}

/// The key of the id `request` names among `secrets`, or the key it writes
/// read back.
///
/// # Errors
///
/// A [`Failure`] of kind `bad_key` where a written key is not one, and of
/// kind `request` where `request` names neither or a secret not handed.
pub fn key(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let keyed: Keyed = read_object(request)?;
    let key = match (keyed.presented, keyed.written) {
        (Some(place), None) => SessionKey::of(whole(secrets, place.secret)?.expose()),
        (None, Some(written)) => SessionKey::read(&written).map_err(|error| Failure::of(&error))?,
        _ => {
            return Err(Failure::new(
                Failure::REQUEST,
                "a key is worked out from `presented` or read from `written`, one of the two",
            ));
        }
    };
    Ok(written(&json!({ "key": key.to_string() })))
}

/// Where the session `request` describes stands, and how long its cookie
/// is kept.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `request` cannot be read.
pub fn standing(request: &str) -> Result<String, Failure> {
    let judged: Judged = read(request)?;
    let mut limits = Limits::new();
    if let Some(idle) = judged.idle {
        limits = limits.idle(Duration::from_secs(idle));
    }
    if let Some(absolute) = judged.absolute {
        limits = limits.absolute(Duration::from_secs(absolute));
    }
    let [created, seen, now] = [judged.created, judged.seen, judged.now].map(Instant::whole_second);
    let standing = limits.standing(created, seen, now);
    let left = limits.left(created, now);
    Ok(written(
        &json!({ "standing": standing.name(), "left": left.as_secs() }),
    ))
}

/// Whether the request `request` describes may change something, its
/// form tokens among `secrets`.
///
/// # Errors
///
/// A [`Failure`] of kind `cross_origin` or `form_token` where the request
/// is refused, `bad_origin` where an origin is none, and `request` where
/// `request` cannot be read or names a secret not handed.
pub fn check(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let checked: Checked = read(request)?;
    let site = CrossSite::new(checked.origins.iter().map(String::as_str))
        .map_err(|error| Failure::of(&error))?;
    let tokens = match &checked.form {
        Some(form) => {
            let expected = whole(secrets, form.expected.secret)?;
            let presented = form
                .presented
                .as_ref()
                .map(|place| whole(secrets, place.secret))
                .transpose()?;
            Some((expected, presented))
        }
        None => None,
    };
    let form = tokens.as_ref().map(|(expected, presented)| {
        Form::new(
            expected,
            presented
                .as_ref()
                .map(|presented| presented.expose().as_str()),
        )
    });
    let sent = site
        .check(
            &checked.method,
            carried(checked.site.as_ref()),
            carried(checked.origin.as_ref()),
            form,
        )
        .map_err(|error| Failure::of(&error))?;
    Ok(written(&json!({ "sent": sent.name() })))
}

#[cfg(test)]
mod tests;
