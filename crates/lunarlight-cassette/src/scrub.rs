//! What a recording keeps, and what it replaces.

use std::collections::{BTreeMap, BTreeSet};

use lunarlight_redact::{Builder, Gate, Redactor, RuleError, spellings};
use lunarlight_secret::{REDACTED, Secret};
use serde_json::{Map, Value};

use crate::body::{Body, OmittedKind};
use crate::cassette::{Answered, Asked, Cassette, Exchange};
use crate::credentials;
use crate::ids::{Given, Ids};
use crate::json::{self, Rewrite};
use crate::leak::{self, Leaks};
use crate::marker::{Marked, alone, outside};
use crate::messages;
use crate::read::ReadError;

/// The response headers that are kept: those that say something about the
/// answer itself. Most others are of the servers it came through, and change
/// with every answer.
pub(crate) const KEPT: &[&str] = &[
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

/// The first bytes of a compressed container: gzip, zlib at each level, zip
/// (a file, an empty archive and a spanned one), zstd, xz, bzip2 and 7-Zip.
/// The gate reads no compressed text, so a body that is no text and opens
/// with one of them is left out whole, whatever its headers say.
pub(crate) const COMPRESSED_MAGIC: &[&[u8]] = &[
    &[0x1f, 0x8b],
    &[0x78, 0x01],
    &[0x78, 0x5e],
    &[0x78, 0x9c],
    &[0x78, 0xda],
    b"PK\x03\x04",
    b"PK\x05\x06",
    b"PK\x07\x08",
    &[0x28, 0xb5, 0x2f, 0xfd],
    &[0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00],
    b"BZh",
    &[0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c],
];

/// The media types of a compressed container, brotli's among them, which
/// opens with no bytes of its own. A body sent as one of them is left out
/// whole, as one with a `Content-Encoding` is.
pub(crate) const COMPRESSED_TYPES: &[&str] = &[
    "application/gzip",
    "application/x-gzip",
    "application/zip",
    "application/x-zip-compressed",
    "application/zstd",
    "application/x-xz",
    "application/x-bzip2",
    "application/x-brotli",
    "application/x-compress",
    "application/x-7z-compressed",
];

/// The longest body that is kept, unless a [`Scrub`] says otherwise.
pub(crate) const MOST_BODY_BYTES: usize = 1 << 20;

/// The fewest characters a value the rules take out of a request's URL has
/// for it to be looked for in the rest of the recording.
///
/// Every value the rules take out of a URL is a credential to them, but a
/// short one is also a word, a number or an id that a body holds for other
/// reasons: `?code=12` would take every `12` out of the answer, and the gate
/// would refuse a recording for each `12` it still holds in any spelling. A
/// password is told by how it reads from 8 characters on, and a token is
/// longer than that, so 8 is where a value is worth looking for elsewhere.
/// Shorter ones are still taken out of the URL itself.
pub const SHORTEST_FROM_URL: usize = 8;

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
    /// The headers a test keeps as they are, though their names say they
    /// carry a credential.
    shown: Vec<String>,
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
            shown: Vec::new(),
            longest: MOST_BODY_BYTES,
        }
    }
}

/// Why a recording is not handed over.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScrubError {
    /// A credential is still in it.
    Leak(Leaks),
    /// The rules of the redactor are not ones it can be made of.
    Rules(RuleError),
    /// It is nothing a reader takes.
    Format(ReadError),
}

impl ScrubError {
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

impl ScrubError {
    fn message(&self) -> lunarlight_said::Message<'_> {
        match self {
            Self::Leak(leaks) => leaks.message(),
            Self::Rules(error) => messages::refused_rules(&error.to_string()).into_owned(),
            Self::Format(error) => error.message(),
        }
    }
}

lunarlight_said::says!(ScrubError);

impl std::error::Error for ScrubError {}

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

    /// Keeps the value of the header `name` as it is, though its name says it
    /// carries a credential: a webhook's signature that a replay checks. Its
    /// value is then no secret the gate looks for elsewhere either.
    #[must_use]
    pub fn showing(mut self, name: &str) -> Self {
        self.shown.push(name.to_owned());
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
    pub fn scrubbed(&self, cassette: &Cassette) -> Result<Cassette, ScrubError> {
        let mut secrets = self.secrets.clone();
        secrets.extend(credentials_in(cassette, &self.shown));
        // A blank one is in every text.
        secrets.retain(|secret| !secret.expose().trim().is_empty());
        let rules = self.redact.clone().marker(REDACTED);
        // What the rules take out of a request's URL is looked for in every
        // exchange: an answer before it may have handed the URL out.
        let found = from_urls(&knowing(&rules, &secrets)?, cassette);
        secrets.extend(found);
        let gate = Gate::new(&secrets).map_err(ScrubError::Rules)?;
        let mut redact = Redact::new(knowing(&rules, &secrets)?, &self.shown);
        let redacted = each(cassette, |exchange| {
            self.redacted(exchange, &mut redact, &gate)
        });
        leak::check(&gate, &redacted, &self.shown).map_err(ScrubError::Leak)?;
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
            leak::check(&gate, &replaced, &self.shown).map_err(ScrubError::Leak)?;
        }
        Ok(replaced)
    }

    /// `exchange` without its credentials, and without what is not kept.
    fn redacted(&self, exchange: &Exchange, by: &mut Redact<'_>, gate: &Gate) -> Exchange {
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
    /// be taken out, or could not be seen: it is compressed, as a header says
    /// or as its first bytes do.
    fn keep(&self, headers: &[(String, String)], body: &mut Body, gate: &Gate) {
        let Some(bytes) = body.bytes() else { return };
        let text = std::str::from_utf8(bytes).is_ok();
        let compressed = headers.iter().any(|(name, value)| {
            name.eq_ignore_ascii_case("content-encoding")
                || (name.eq_ignore_ascii_case("content-type") && compressed_type(value))
        }) || (!text && compressed_bytes(bytes));
        if bytes.len() > self.longest {
            *body = Body::Omitted(OmittedKind::TooLong);
        } else if !bytes.is_empty() && (compressed || (!text && gate.finds(bytes))) {
            *body = Body::Omitted(OmittedKind::Secret);
        }
    }
}

/// Whether the media type `value` of a `Content-Type` is that of a compressed
/// container, whatever its parameters and its case.
fn compressed_type(value: &str) -> bool {
    let essence = value.split(';').next().unwrap_or_default().trim();
    COMPRESSED_TYPES
        .iter()
        .any(|one| one.eq_ignore_ascii_case(essence))
}

/// Whether `bytes` open with the first bytes of a compressed container.
fn compressed_bytes(bytes: &[u8]) -> bool {
    COMPRESSED_MAGIC
        .iter()
        .any(|magic| bytes.starts_with(magic))
}

/// Whether a header says how long a body was, or how it was sent, and so
/// nothing of the body a cassette holds.
fn of_the_wire(name: &str, value: &str) -> bool {
    let is = |other| name.eq_ignore_ascii_case(other);
    is("content-length")
        || is("transfer-encoding")
        || (is("content-encoding") && value.eq_ignore_ascii_case("identity"))
}

/// A redactor of `rules` that also removes `secrets`, each as it may be
/// written in a text: as it is, escaped as a URL, a form or JSON escapes
/// it, and in each of redact's spellings. What is written in another way is
/// for the gate to find.
fn knowing(rules: &Builder, secrets: &[Secret<String>]) -> Result<Redactor, ScrubError> {
    let spelled = secrets.iter().flat_map(spellings).collect();
    rules
        .clone()
        .known(spelled)
        .build()
        .map_err(ScrubError::Rules)
}

/// What `redactor` takes out of the URL of each request of `cassette`,
/// around the markers in it, of [`SHORTEST_FROM_URL`] characters or more,
/// each once.
fn from_urls(redactor: &Redactor, cassette: &Cassette) -> Vec<Secret<String>> {
    let urls = cassette
        .exchanges
        .iter()
        .map(|exchange| &exchange.request.url);
    let pieces = urls.flat_map(|url| Marked::new(url).around);
    let taken: Vec<Secret<String>> = pieces
        .flat_map(|piece| redactor.taken(piece))
        .filter(|value| value.expose().chars().count() >= SHORTEST_FROM_URL)
        .collect();
    // Each once, where it was first found, told by a set of what the
    // secrets themselves hold: a cassette of many exchanges, each with a
    // token of its own, is not compared value by value with every other,
    // and no copy of a value is made outside its secret.
    let first: Vec<bool> = {
        let mut seen = BTreeSet::new();
        taken
            .iter()
            .map(|value| seen.insert(value.expose().as_str()))
            .collect()
    };
    taken
        .into_iter()
        .zip(first)
        .filter_map(|(value, first)| first.then_some(value))
        .collect()
}

/// The credentials the headers of `cassette` carry, which may be in a body as
/// well, but for those of the headers `shown`.
fn credentials_in<'c>(
    cassette: &'c Cassette,
    shown: &'c [String],
) -> impl Iterator<Item = Secret<String>> + 'c {
    cassette
        .exchanges
        .iter()
        .flat_map(|exchange| {
            let response = exchange.answer.iter().flat_map(|answer| &answer.headers);
            exchange.request.headers.iter().chain(response)
        })
        .filter(|(name, _)| credentials::carries(name, shown))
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
        unconnected: exchange.unconnected,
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
struct Redact<'s> {
    redactor: Redactor,
    /// The headers a test keeps as they are.
    shown: &'s [String],
    texts: BTreeMap<String, String>,
    /// Whether what is under a name is a credential, as far as the name says.
    names: BTreeMap<String, bool>,
}

impl<'s> Redact<'s> {
    fn new(redactor: Redactor, shown: &'s [String]) -> Self {
        Self {
            redactor,
            shown,
            texts: BTreeMap::new(),
            names: BTreeMap::new(),
        }
    }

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

impl Rewrite for Redact<'_> {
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
        let announces = credentials::withholds(name) || self.under(name, "a value".into());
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

impl Message for Redact<'_> {
    fn line(&mut self, text: &str) -> String {
        outside(text, |piece| self.redactor.text(piece).into_owned())
    }

    /// A header a test shows is kept but for the secrets known to be in it.
    fn header(&mut self, name: &str, value: &str) -> String {
        let shown = self.shown.iter().any(|one| one.eq_ignore_ascii_case(name));
        if credentials::carries(name, self.shown) {
            credentials::masked(name, value)
        } else if !shown && !alone(value) && self.takes(name, &Value::from(value).to_string()) {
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
