//! What a recording keeps, and what it replaces.

use std::collections::BTreeMap;
use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use lunarlight_redact::{Builder, Redactor, RuleError};
use lunarlight_secret::{REDACTED, Secret};
use serde_json::{Map, Value};

use crate::body::{Body, OmittedKind};
use crate::cassette::{Answered, Asked, Cassette, Exchange};
use crate::credentials;
use crate::ids::{Given, Ids};
use crate::json::{self, Rewrite};
use crate::leak::{Gate, Leaks};
use crate::marker::{alone, outside};
use crate::read::ReadError;

/// The response headers that are kept: those that say something about the
/// answer itself. Most others are of the servers it came through, and change
/// with every answer.
const KEPT: &[&str] = &[
    "allow",
    "content-encoding",
    "content-type",
    "deprecation",
    "etag",
    "last-modified",
    "link",
    "location",
    "retry-after",
    "set-cookie",
    "sunset",
    "www-authenticate",
];

/// The longest body that is kept, unless a [`Scrub`] says otherwise.
const LONGEST_BODY: usize = 1 << 20;

/// What a recording keeps, and what it replaces, before it is written.
///
/// It starts with all that is known to be a credential: what
/// `lunarlight-redact` removes, what the headers for one carry, and every
/// secret the recorder sent.
#[derive(Debug, Clone)]
pub struct Scrub {
    redact: Builder,
    secrets: Vec<Secret<String>>,
    /// What is replaced is held as a secret: it is an account or a name that
    /// is not to be written.
    replace: Vec<(Secret<String>, String)>,
    ids: Option<Ids>,
    headers: Vec<String>,
    longest: usize,
}

impl Default for Scrub {
    fn default() -> Self {
        Self {
            redact: Redactor::builder(),
            secrets: Vec::new(),
            replace: Vec::new(),
            ids: None,
            headers: KEPT.iter().map(|&name| name.to_owned()).collect(),
            longest: LONGEST_BODY,
        }
    }
}

/// Why a recording is not handed over.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// A credential is still in it.
    Leak(Leaks),
    /// The rules of the redactor are not ones it can be made of.
    Rules(RuleError),
    /// It is nothing a reader takes.
    Format(ReadError),
}

impl Refused {
    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as. What was wrong with the rules or
    /// the format is the inner error's own kind.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Leak(_) => "leak",
            Self::Rules(_) => "rules",
            Self::Format(_) => "format",
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Leak(leaks) => leaks.fmt(f),
            Self::Rules(error) => error.fmt(f),
            Self::Format(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Refused {}

impl Scrub {
    /// Removes what a redactor of `rules` does. Its marker and its known values
    /// are the recorder's own.
    #[must_use]
    pub fn redacting(mut self, rules: Builder) -> Self {
        self.redact = rules;
        self
    }

    /// Also removes `secrets`, and refuses a recording that still holds one:
    /// for what the process knows and the recorder does not send.
    #[must_use]
    pub fn knowing(mut self, secrets: impl IntoIterator<Item = Secret<String>>) -> Self {
        self.secrets.extend(secrets);
        self
    }

    /// Writes `to` wherever `from` is.
    #[must_use]
    pub fn replacing(mut self, from: &str, to: &str) -> Self {
        self.replace.push((Secret::new(from), to.to_owned()));
        self
    }

    /// Renumbers `ids`, other than those [`replacing`](Self::replacing) writes.
    #[must_use]
    pub fn renumbering(mut self, ids: Ids) -> Self {
        self.ids = Some(ids);
        self
    }

    /// Also keeps the response header `name`.
    #[must_use]
    pub fn keeping(mut self, name: &str) -> Self {
        self.headers.push(name.to_owned());
        self
    }

    /// Leaves out a body that is longer than `bytes`.
    #[must_use]
    pub const fn at_most(mut self, bytes: usize) -> Self {
        self.longest = bytes;
        self
    }

    /// `cassette`, scrubbed: for one that was recorded elsewhere, or before
    /// these rules.
    ///
    /// What is removed is looked for before anything is replaced as well as
    /// after, because a secret with other digits in it is found by nobody.
    ///
    /// # Errors
    ///
    /// When a credential is left in it, or the rules are none.
    pub fn scrubbed(&self, cassette: &Cassette) -> Result<Cassette, Refused> {
        let mut secrets = self.secrets.clone();
        secrets.extend(credentials_in(cassette));
        // A blank one is in every text.
        secrets.retain(|secret| !secret.expose().trim().is_empty());
        let gate = Gate::new(&secrets).ok_or(Refused::Rules(RuleError::Known))?;
        let spelled = secrets.iter().flat_map(spellings).collect();
        let redactor = self
            .redact
            .clone()
            .marker(REDACTED)
            .known(spelled)
            .build()
            .map_err(Refused::Rules)?;
        let mut redact = Redact {
            redactor,
            texts: BTreeMap::new(),
            names: BTreeMap::new(),
        };
        let redacted = each(cassette, |exchange| {
            self.redacted(exchange, &mut redact, &gate)
        });
        gate.check(&redacted).map_err(Refused::Leak)?;
        let mut replace = Replace {
            pairs: &self.replace,
            ids: self.ids.as_ref().map(|ids| {
                Given::new(
                    ids,
                    self.replace.iter().map(|(_, to)| to.as_str()).collect(),
                )
            }),
        };
        let replaced = each(&redacted, |exchange| rewritten(exchange, &mut replace));
        if replaced != redacted {
            gate.check(&replaced).map_err(Refused::Leak)?;
        }
        Ok(replaced)
    }

    /// `exchange` without its credentials, and without what is not kept.
    fn redacted(&self, exchange: &Exchange, by: &mut Redact, gate: &Gate) -> Exchange {
        let mut kept = exchange.clone();
        let request = &mut kept.request.headers;
        request.retain(|(name, value)| !of_the_wire(name, value));
        self.keep(&kept.request.headers, &mut kept.request.body, gate);
        if let Ok(response) = &mut kept.answer {
            response.headers.retain(|(name, value)| {
                !of_the_wire(name, value)
                    && self
                        .headers
                        .iter()
                        .any(|one| one.eq_ignore_ascii_case(name))
            });
            self.keep(&response.headers, &mut response.body, gate);
        }
        rewritten(&kept, by)
    }

    /// Leaves `body` out where it is too long, or where a secret in it cannot
    /// be taken out, or could not be seen.
    fn keep(&self, headers: &[(String, String)], body: &mut Body, gate: &Gate) {
        let Some(bytes) = body.bytes() else { return };
        let mut names = headers.iter().map(|(name, _)| name);
        let compressed = names.any(|name| name.eq_ignore_ascii_case("content-encoding"));
        let text = std::str::from_utf8(bytes).is_ok();
        if bytes.len() > self.longest {
            *body = Body::Omitted(OmittedKind::TooLong);
        } else if !bytes.is_empty() && (compressed || (!text && gate.finds(bytes))) {
            *body = Body::Omitted(OmittedKind::Secret);
        }
    }
}

/// Whether a header says how long a body was, or how it was sent, and so
/// nothing of the body a cassette holds.
fn of_the_wire(name: &str, value: &str) -> bool {
    let is = |other| name.eq_ignore_ascii_case(other);
    is("content-length")
        || is("transfer-encoding")
        || (is("content-encoding") && value.eq_ignore_ascii_case("identity"))
}

/// `secret` as it may be written in a text that is not JSON: as it is, in a
/// form, in a URL and in Base64. What is written in another way is for the gate
/// to find.
fn spellings(secret: &Secret<String>) -> [Secret<String>; 4] {
    let value = secret.expose();
    let form: String = form_urlencoded::byte_serialize(value.as_bytes()).collect();
    [
        secret.clone(),
        Secret::new(form.replace('+', "%20")),
        Secret::new(form),
        Secret::new(STANDARD_NO_PAD.encode(value)),
    ]
}

/// The credentials the headers of `cassette` carry, which may be in a body as
/// well.
fn credentials_in(cassette: &Cassette) -> impl Iterator<Item = Secret<String>> {
    cassette
        .exchanges
        .iter()
        .flat_map(|exchange| {
            let response = exchange.answer.iter().flat_map(|answer| &answer.headers);
            exchange.request.headers.iter().chain(response)
        })
        .filter(|(name, _)| credentials::carries(name))
        .flat_map(|(name, value)| credentials::held(name, value))
        .map(Secret::new)
}

fn each(cassette: &Cassette, change: impl FnMut(&Exchange) -> Exchange) -> Cassette {
    Cassette {
        recorded_at: cassette.recorded_at,
        exchanges: cassette.exchanges.iter().map(change).collect(),
    }
}

/// `exchange` as `by` rewrites it, in the order it reads in.
fn rewritten<M: Message>(exchange: &Exchange, by: &mut M) -> Exchange {
    let Exchange {
        request, answer, ..
    } = exchange;
    Exchange {
        request: Asked {
            method: request.method.clone(),
            url: by.line(&request.url),
            headers: headers(&request.headers, by),
            body: body(&request.body, by),
        },
        answer: answer
            .as_ref()
            .map_err(|failure| *failure)
            .map(|response| Answered {
                status: response.status,
                headers: headers(&response.headers, by),
                body: body(&response.body, by),
            }),
        latency_ms: exchange.latency_ms,
    }
}

fn headers<M: Message>(headers: &[(String, String)], by: &mut M) -> Vec<(String, String)> {
    let headers = headers.iter();
    headers
        .map(|(name, value)| (name.clone(), by.header(name, value)))
        .collect()
}

/// A body that is no text is left as it is.
fn body<M: Message>(body: &Body, by: &mut M) -> Body {
    let text = body
        .bytes()
        .and_then(|bytes| std::str::from_utf8(bytes).ok());
    let Some(text) = text else {
        return body.clone();
    };
    let new = json::rewritten(text, by).unwrap_or_else(|| by.text(text));
    if new == text {
        return body.clone();
    }
    Body::Held {
        bytes: new.into_bytes(),
        scrubbed: true,
    }
}

/// Takes the credentials out.
///
/// A list of a thousand notes has the same names a thousand times, so what was
/// made of a text is remembered.
struct Redact {
    redactor: Redactor,
    texts: BTreeMap<String, String>,
    /// Whether what is under a name is a credential, as far as the name says.
    names: BTreeMap<String, bool>,
}

impl Redact {
    /// Whether `value` goes whole, for being under `name`, or for holding
    /// more values than a redactor reads: what was not read is not written.
    fn under(&self, name: &str, value: Value) -> bool {
        let mut member = Value::Object(Map::from_iter([(name.to_owned(), value)]));
        if self.redactor.value(&mut member).is_err() {
            return true;
        }
        let mut held = member.as_object().into_iter().flat_map(Map::values);
        held.any(|held| held == REDACTED)
    }

    /// `text`, which is no JSON document. A line of it may hold one, as in a
    /// stream of events.
    fn redacted(&mut self, text: &str) -> String {
        let lines: String = text
            .split_inclusive('\n')
            .map(|line| {
                let (before, from) = line.split_at(line.find(['{', '[']).unwrap_or(line.len()));
                let document = json::rewritten(from, self);
                document.map_or_else(|| line.to_owned(), |new| format!("{before}{new}"))
            })
            .collect();
        self.redactor.text(&lines).into_owned()
    }
}

impl Rewrite for Redact {
    /// A string may hold a document of its own. A marker is put into one as
    /// JSON, which a redactor of text does not do.
    fn text(&mut self, text: &str) -> String {
        if let Some(known) = self.texts.get(text) {
            return known.clone();
        }
        let redacted = json::rewritten(text, self).unwrap_or_else(|| self.redacted(text));
        self.texts.insert(text.to_owned(), redacted.clone());
        redacted
    }

    /// The name is asked about first, because it alone says no of most. Where
    /// it says yes the value may still say no: `"pass": "ok"` is no password.
    fn takes(&mut self, name: &str, raw: &str) -> bool {
        self.announces(name) && self.under(name, serde_json::from_str(raw).unwrap_or_default())
    }

    fn announces(&mut self, name: &str) -> bool {
        if let Some(known) = self.names.get(name) {
            return *known;
        }
        let announces = credentials::carries(name) || self.under(name, "a value".into());
        self.names.insert(name.to_owned(), announces);
        announces
    }
}

/// How a rewrite reads what is not a body.
trait Message: Rewrite {
    /// A URL or the value of a header, which may have named markers in it.
    fn line(&mut self, text: &str) -> String;

    fn header(&mut self, name: &str, value: &str) -> String;
}

impl Message for Redact {
    fn line(&mut self, text: &str) -> String {
        outside(text, |piece| self.redactor.text(piece).into_owned())
    }

    fn header(&mut self, name: &str, value: &str) -> String {
        if credentials::carries(name) {
            credentials::masked(name, value)
        } else if !alone(value) && self.takes(name, &Value::from(value).to_string()) {
            REDACTED.to_owned()
        } else {
            self.line(value)
        }
    }
}

/// Writes other names and other ids.
struct Replace<'s> {
    pairs: &'s [(Secret<String>, String)],
    ids: Option<Given<'s>>,
}

impl Rewrite for Replace<'_> {
    fn text(&mut self, text: &str) -> String {
        outside(text, |piece| {
            let pairs = self.pairs.iter();
            let replaced = pairs.fold(piece.to_owned(), |text, (from, to)| {
                text.replace(from.expose().as_str(), to)
            });
            match &mut self.ids {
                Some(ids) => ids.renumbered(&replaced),
                None => replaced,
            }
        })
    }

    fn takes(&mut self, _: &str, _: &str) -> bool {
        false
    }

    fn announces(&mut self, _: &str) -> bool {
        false
    }
}

impl Message for Replace<'_> {
    fn line(&mut self, text: &str) -> String {
        self.text(text)
    }

    fn header(&mut self, _: &str, value: &str) -> String {
        self.text(value)
    }
}

#[cfg(test)]
mod tests;
