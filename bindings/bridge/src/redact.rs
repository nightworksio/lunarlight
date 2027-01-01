//! The redactor, from rules written as JSON, and the parts of redact beside
//! it: the values learned while the process runs, the gate, the spellings of
//! a value and the matching by shape.
//!
//! The rules are those of `lunarlight_redact::Builder`, and anything left out
//! is what ships: the marker `[REDACTED]`, the keys of the sets `credentials`
//! and `private_content`, and the standard shapes. Forgetting a rule must not
//! be how a token is logged, here as anywhere.
//!
//! ```text
//! { "marker": "[GONE]",
//!   "named_known": true,
//!   "keys": { "sets": ["credentials"], "named": [], "holding": [], "ending": [] },
//!   "shapes": [{ "name": "acme", "pattern": "acme_[a-z]{8}", "proof": "acme_abcdefgh" },
//!              { "name": "account", "pattern": "account ([A-Z0-9 ]+)", "checksum": "iban" }],
//!   "known": [0, 1],
//!   "replaced": [{ "text": "<host>", "known": [4] }],
//!   "shortest_known": 4,
//!   "references": { "named": ["secret"] },
//!   "handed": [2],
//!   "marker_key": 3 }
//! ```
//!
//! `known` names values this process holds, each the place of a secret
//! handle among those the call is handed, as the `secret` module says, and
//! reported under the secret's name: a value a redactor is told of crosses
//! as text nowhere, and neither does one the values learned keep, nor one a
//! gate looks for. `replaced` names more of them, each written as the text
//! beside it, and a value shorter than `shortest_known` characters is not
//! looked for, which `Redactor::left_out` tells of. With `named_known`, each is written as
//! `[REDACTED:NAME]` where its name can be shown, as
//! `lunarlight_redact::Builder::named_known` says.
//!
//! `marker_key` names the key each marker is drawn from its value with, a
//! secret handle as `known` is, whose value is the key's bytes: 32 or more,
//! and random. Left out, no marker is drawn, as
//! `lunarlight_redact::Builder::marker_key` says.
//!
//! `references` are keys, written as `keys` is, under which a secret's name
//! is left, and with them a marker that names a secret, as
//! `lunarlight_redact::Builder::references` says; an empty object reads the
//! markers alone. `handed` names values the host shows a person on purpose,
//! each a secret handle as `known` is, left where each stands alone, as
//! `lunarlight_redact::Redactor::handing` says. They are a redactor's
//! alone: the rules of values learned or of a cassette's scrub that hand
//! one are refused.
//!
//! `keys` may also be a list, for keys put together in an order of their
//! own, each piece `{ "set": "credentials" }`, `{ "named": […] }`,
//! `{ "holding": […] }` or `{ "ending": […] }`: where several keys hold one,
//! the first names it in the report. A shape may also be
//! `{ "name", "after" }`, the segment of a URL's path after the prefix
//! `after`, as `Shape::segment_after` takes one, or `{ "standard": <n> }`,
//! the shape that ships at that place of [`standard`], for a list that adds
//! to them or leaves some out, and a host that makes a shape before its
//! redactor checks it with [`check_shape`]. A
//! rule that cannot be made says what it is about in its detail: `marker`,
//! or the shape's `name` and the `reason`. A host that reads its rules
//! value by value writes them with [`written::Writing`], which holds each
//! value it names as a secret.
//!
//! A [`Redactor`] is made once from its rules and asked of every text, a
//! value written as JSON, or a [`Stream`] of bytes. A [`Gate`] answers
//! whether a text holds a known secret, however it is written, an
//! [`Alike`] where two values differ but for their shape, and [`Learned`]
//! holds the values learned while the process runs, letting go of each by a
//! clock: one the host reads when it is asked, or a [`Told`] the host sets.
//! How they are held is set before the first is learned, and refused after.

use std::borrow::Cow;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_redact::{
    Builder, Checksum, Leak, LearnedBuilder, MOST_DEPTH, MarkerKey, Report, RuleError, Shape,
    TooMany,
};
use serde::Deserialize;
use serde_json::{Value, json};

use self::keys::{GivenKeys, keys};
use crate::failure::{Failure, read, written};
use crate::given::never_null;
use crate::object::read_object;
use crate::secret::{Secret, Written, handed, instant, text, whole};

/// What stands in place of what is removed, unless the rules name another:
/// the marker of `lunarlight-secret`, as the engine's own default is.
pub const MARKER: &str = lunarlight_secret::REDACTED;

/// How many values a redactor reads of one value, the value itself
/// included, before it refuses it as `too_many`.
pub const MOST_VALUES: usize = lunarlight_redact::MOST_VALUES;

/// The rules of a redactor, as JSON gives them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rules {
    #[serde(default, deserialize_with = "never_null")]
    marker: Option<String>,
    #[serde(default)]
    named_known: bool,
    #[serde(default, deserialize_with = "never_null")]
    keys: Option<GivenKeys>,
    #[serde(default, deserialize_with = "never_null")]
    shapes: Option<Vec<Given>>,
    #[serde(default)]
    known: Vec<usize>,
    #[serde(default)]
    replaced: Vec<Replaced>,
    #[serde(default, deserialize_with = "never_null")]
    shortest_known: Option<NonZeroUsize>,
    #[serde(default, deserialize_with = "never_null")]
    references: Option<GivenKeys>,
    #[serde(default)]
    handed: Vec<usize>,
    #[serde(default, deserialize_with = "never_null")]
    marker_key: Option<usize>,
}

/// Known values, each by its place, that one text of their own replaces.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replaced {
    text: String,
    known: Vec<usize>,
}

/// Why rules that hand a value are refused where no redactor is made of
/// them alone.
const HANDS: &str =
    "values handed are a redactor's alone: hand them to the redactor that shows them";

/// A shape of one's own, the segment of a path after a prefix, or one that
/// ships by its place.
#[derive(Deserialize)]
#[serde(untagged)]
enum Given {
    Own(GivenShape),
    After(After),
    Standard(Standard),
}

/// The segment of a URL's path that follows a prefix, as
/// `Shape::segment_after` takes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    name: String,
    after: String,
}

/// A shape that ships, by its place among them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Standard {
    standard: usize,
}

/// A shape, with the pattern what it finds must also hold, and the checksum
/// it must hold to, by the name every language gives it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GivenShape {
    name: String,
    pattern: String,
    #[serde(default, deserialize_with = "never_null")]
    proof: Option<Proof>,
    #[serde(default, deserialize_with = "never_null")]
    checksum: Option<String>,
}

/// What has to be found in what a shape would remove: one pattern, or a list of
/// them that must all be.
#[derive(Deserialize)]
#[serde(untagged)]
enum Proof {
    One(String),
    All(Vec<String>),
}

impl Proof {
    fn into_patterns(self) -> Vec<String> {
        match self {
            Self::One(pattern) => vec![pattern],
            Self::All(patterns) => patterns,
        }
    }
}

/// The rules `rules` describe, each value they know the one at its place
/// in `secrets`, before a redactor is made of them: a marker it cannot have
/// is refused only then.
fn builder(rules: &str, secrets: &[&Secret]) -> Result<Builder, Failure> {
    let rules: Rules = read_object(rules)?;
    if rules.hands() {
        return Err(Failure::new(Failure::REQUEST, HANDS));
    }
    built(rules, secrets)
}

impl Rules {
    /// Whether they name a secret the call is handed: a cassette's scrub is
    /// told of each on its own, so its rules know none, hand none and draw
    /// no marker with one.
    #[cfg(feature = "cassette")]
    pub(crate) const fn knows(&self) -> bool {
        !self.known.is_empty()
            || !self.replaced.is_empty()
            || self.hands()
            || self.marker_key.is_some()
    }

    /// Whether they hand a value.
    const fn hands(&self) -> bool {
        !self.handed.is_empty()
    }
}

/// The rules `rules` read as, each value they know the one at its place in
/// `secrets`, before a redactor is made of them.
///
/// # Errors
///
/// A [`Failure`] of kind `pattern` for a shape that cannot be made, and of
/// kind `request` for a checksum there is none of, a place no shape ships
/// at, or a value the call was not handed or that is not UTF-8, and of kind
/// `marker_key` for a key too short to draw markers with.
pub(crate) fn built(rules: Rules, secrets: &[&Secret]) -> Result<Builder, Failure> {
    let mut builder = lunarlight_redact::Redactor::builder().named_known(rules.named_known);
    if let Some(marker) = &rules.marker {
        builder = builder.marker(marker);
    }
    if let Some(sets) = &rules.keys {
        builder = builder.keys(keys(sets));
    }
    if let Some(references) = &rules.references {
        builder = builder.references(keys(references));
    }
    if let Some(given) = rules.shapes {
        let shapes = given.into_iter().map(made).collect::<Result<_, _>>()?;
        builder = builder.shapes(shapes);
    }
    if let Some(place) = rules.marker_key {
        let key = handed(secrets, place)?;
        let key = lunarlight_secret::Secret::named_if(key.name(), key.expose());
        builder = builder.marker_key(MarkerKey::new(key).map_err(failed)?);
    }
    if let Some(shortest) = rules.shortest_known {
        builder = builder.shortest_known(shortest);
    }
    let each = |places: Vec<usize>| -> Result<Vec<_>, Failure> {
        places
            .into_iter()
            .map(|place| whole(secrets, place))
            .collect()
    };
    for Replaced { text, known } in rules.replaced {
        builder = builder.known_as(&text, each(known)?);
    }
    Ok(builder.known(each(rules.known)?))
}

/// The shape `given` describes. A checksum it names that there is none of
/// is a request that cannot be read, as a set of keys that does not ship is,
/// and the refusal names the checksum it most likely meant.
fn shape(given: GivenShape) -> Result<Shape, Failure> {
    let checksum = given
        .checksum
        .map(|name| Checksum::named(&name).ok_or_else(|| unknown_checksum(&name)))
        .transpose()?;
    let shape = Shape::new(&given.name, &given.pattern).map_err(failed)?;
    let shape = given
        .proof
        .map(Proof::into_patterns)
        .unwrap_or_default()
        .iter()
        .try_fold(shape, |shape, proof| shape.proven_by(proof))
        .map_err(failed)?;
    Ok(match checksum {
        Some(checksum) => shape.checked_by(checksum),
        None => shape,
    })
}

/// The refusal of a checksum called `name`, which there is none of.
fn unknown_checksum(name: &str) -> Failure {
    Failure::new(Failure::REQUEST, Checksum::unknown(name))
}

/// The shape `given` names.
fn made(given: Given) -> Result<Shape, Failure> {
    match given {
        Given::Own(own) => shape(own),
        Given::After(After { name, after }) => Shape::segment_after(&name, &after).map_err(failed),
        Given::Standard(Standard { standard }) => {
            let shapes = Shape::standard().map_err(failed)?;
            shapes.into_iter().nth(standard).ok_or_else(|| {
                Failure::new(
                    Failure::REQUEST,
                    format_args!("there is no shape that ships at {standard}"),
                )
            })
        }
    }
}

/// The names of the shapes that ship, in their order, as JSON: a shape is
/// named in rules by its place in this list.
///
/// # Errors
///
/// A [`Failure`] of kind `pattern`, which none of them is: it is answered
/// rather than hidden, because a shape left out in silence is a leak.
pub fn standard() -> Result<String, Failure> {
    let shapes = Shape::standard().map_err(failed)?;
    let names: Vec<&str> = shapes.iter().map(Shape::name).collect();
    Ok(written(&names))
}

/// Checks the shape `shape`, written as a shape is in rules, as a redactor
/// made with it checks it.
///
/// # Errors
///
/// A [`Failure`] of kind `pattern` where its pattern, its proof or its
/// prefix cannot be read, and of kind `request` where `shape` is not of a
/// shape's form, names a checksum there is none of, or a place no shape
/// ships at.
pub fn check_shape(shape: &str) -> Result<(), Failure> {
    made(read(shape)?).map(drop)
}

/// `error` as the host is told it, by its kind, with what it is about: the
/// marker, or the shape's name and the reason, from which a package builds
/// its own error.
fn failed(error: RuleError) -> Failure {
    let failure = Failure::new(error.kind(), &error);
    match error {
        RuleError::Marker { marker } => failure.with("marker", marker),
        RuleError::Pattern { name, reason } => failure.with("name", name).with("reason", reason),
        _ => failure,
    }
}

/// A redactor, made once from its rules and used for every text.
#[derive(Debug, Clone)]
pub struct Redactor(lunarlight_redact::Redactor);

impl Redactor {
    /// The redactor `rules` describe, each value they know the one at its
    /// place in `secrets`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the kind of the `RuleError`, `marker`, `pattern`,
    /// `replacement`, `marker_key` or `known`,
    /// or of kind `request` where `rules` is not JSON of the shape above or
    /// names a value it was not handed.
    pub fn new(rules: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let mut rules: Rules = read_object(rules)?;
        let shown = std::mem::take(&mut rules.handed)
            .into_iter()
            .map(|place| whole(secrets, place))
            .collect::<Result<Vec<_>, _>>()?;
        let redactor = built(rules, secrets)?.build().map_err(failed)?;
        redactor.handing(&shown).map(Self).map_err(failed)
    }

    /// The engine's redactor, which a trace's texts pass through.
    #[cfg(feature = "trace")]
    pub(crate) const fn engine(&self) -> &lunarlight_redact::Redactor {
        &self.0
    }

    /// `text` without what the rules match, and the report:
    /// `{ "text", "report" }`.
    #[must_use]
    pub fn text(&self, text: &str) -> String {
        written(&self.answer(text))
    }

    /// Each text of `texts`, a JSON list of texts, as [`text`](Self::text)
    /// answers it, as a JSON list in the same order. A host that crosses a
    /// boundary for each call, as a phone's app does into its native code,
    /// redacts a batch of log lines with one crossing.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `texts` is not a list of
    /// texts. It quotes nothing of them.
    pub fn texts(&self, texts: &str) -> Result<String, Failure> {
        let texts: Vec<String> = read(texts)?;
        let answers: Vec<Value> = texts.iter().map(|text| self.answer(text)).collect();
        Ok(written(&answers))
    }

    /// `text` without what the rules match, and the report, as
    /// [`text`](Self::text) writes them.
    fn answer(&self, text: &str) -> Value {
        let mut report = Report::default();
        let text = self.0.text_reported(text, &mut report);
        json!({ "text": text, "report": report })
    }

    /// The names of the known values that are not looked for, as each is
    /// shorter than `shortest_known` says, as a JSON list: null for one
    /// without a name, and never a value. A host warns of them, as each is
    /// shown wherever it is written.
    #[must_use]
    pub fn left_out(&self) -> String {
        written(&self.0.left_out())
    }

    /// What [`text`](Self::text) takes out of `text`, each a secret: what
    /// each marker it writes stands for, in their order. A marker that was
    /// in `text` already is none of them. Each is a credential, so it leaves
    /// as a handle, never as text.
    #[must_use]
    pub fn taken(&self, text: &str) -> Vec<Secret> {
        let taken = self.0.taken(text).into_iter();
        taken
            .map(|value| Secret::of_text(value.expose().clone(), None))
            .collect()
    }

    /// Each secret the rules find in `text`, as a JSON list of
    /// `{ "rule", "offset", "line" }`: the rule that found it, the byte it
    /// starts at and the line that is on, from 1. Nothing of a secret is in
    /// it.
    #[must_use]
    pub fn scan(&self, text: &str) -> String {
        let found = self.0.scan(text);
        let found = found.iter().map(|secret| {
            let place = secret.place();
            json!({ "rule": secret.rule(), "offset": place.offset(), "line": place.line() })
        });
        written(&Value::from_iter(found))
    }

    /// Whether `text` is a marker and nothing else, for a host that walks a
    /// value of its own and asks whether a field was removed.
    #[must_use]
    pub fn is_marker(&self, text: &str) -> bool {
        self.0.is_marker(text)
    }

    /// The JSON `value` without what the rules match, and the report:
    /// `{ "value", "report" }`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `value` is not JSON, and of
    /// kind `too_many` where it holds more values than a redactor reads,
    /// `lunarlight_redact::MOST_VALUES`: the bound is the engine's, so it is
    /// the same here as anywhere.
    pub fn value(&self, value: &str) -> Result<String, Failure> {
        let mut value = deep(value)?;
        let mut report = Report::default();
        self.0
            .value_reported(&mut value, &mut report)
            .map_err(|error| Failure::new(error.kind(), error))?;
        Ok(written(&json!({ "value": value, "report": report })))
    }

    /// A stream, which reads lines of up to `longest_line` bytes whole
    /// where that is given.
    #[must_use]
    pub fn stream(&self, longest_line: Option<usize>) -> Stream {
        let stream = self.0.stream();
        Stream(match longest_line {
            Some(longest) => stream.longest_line(longest),
            None => stream,
        })
    }
}

/// How deep in lists and objects a list or an object is that the redactor
/// writes the marker for whole: one around the value itself, and
/// [`MOST_DEPTH`] more. What such a list or object holds is never read.
const OPAQUE: usize = MOST_DEPTH + 1;

/// The JSON `value`, with what each list or object [`OPAQUE`] deep holds cut
/// out of it first.
///
/// The redactor reads a value in a loop and writes the marker for a list or
/// an object [`MOST_DEPTH`] down, without reading what it holds. Reading the
/// JSON is what goes down a value one call at a time, so what the redactor
/// would not read is cut out of the text before it is read: however deep a
/// value is written, it is read no more than [`OPAQUE`] deep, which the
/// stack holds, and it is answered as in every other language.
fn deep(json: &str) -> Result<Value, Failure> {
    let json = cut(json);
    let mut reader = serde_json::Deserializer::from_str(&json);
    // The text nests no deeper than `OPAQUE`, which `cut` saw to.
    reader.disable_recursion_limit();
    let value = Value::deserialize(&mut reader).map_err(|error| Failure::request(&error))?;
    reader.end().map_err(|error| Failure::request(&error))?;
    Ok(value)
}

/// `json`, with what each list or object [`OPAQUE`] deep holds left out:
/// `[[…]]` at that depth is `[]`. It is a scan of the text, with no call per
/// level. What is left out is not read, so it is not checked to be JSON
/// either, as the redactor does not look at it.
fn cut(json: &str) -> Cow<'_, str> {
    if within(json, OPAQUE) {
        return Cow::Borrowed(json);
    }
    let mut kept = String::with_capacity(json.len());
    // Where the text that is kept as it is starts, while it is kept.
    let mut from = Some(0_usize);
    let mut depth = 0_usize;
    for (at, bracket) in brackets(json) {
        if matches!(bracket, b'[' | b'{') {
            depth = depth.saturating_add(1);
            if depth == OPAQUE
                && let Some(start) = from.take()
            {
                kept.push_str(json.get(start..=at).unwrap_or_default());
            }
        } else {
            if depth == OPAQUE && from.is_none() {
                from = Some(at);
            }
            depth = depth.saturating_sub(1);
        }
    }
    // A list or an object that is never closed leaves the text unfinished,
    // and reading it then refuses it.
    if let Some(start) = from {
        kept.push_str(json.get(start..).unwrap_or_default());
    }
    Cow::Owned(kept)
}

/// Whether `json` nests lists and objects no more than `most` deep.
fn within(json: &str, most: usize) -> bool {
    let mut depth = 0_usize;
    for (_, bracket) in brackets(json) {
        if matches!(bracket, b'[' | b'{') {
            depth = depth.saturating_add(1);
            if depth > most {
                return false;
            }
        } else {
            depth = depth.saturating_sub(1);
        }
    }
    true
}

/// Each bracket of `json` that opens or closes a list or an object, and
/// where it is. A bracket within a string is text, and an escaped quote ends
/// no string.
fn brackets(json: &str) -> impl Iterator<Item = (usize, u8)> + '_ {
    let mut string = false;
    let mut escaped = false;
    json.bytes().enumerate().filter(move |&(_, byte)| {
        if escaped {
            escaped = false;
        } else if string {
            match byte {
                b'\\' => escaped = true,
                b'"' => string = false,
                _ => {}
            }
        } else if byte == b'"' {
            string = true;
        } else {
            return matches!(byte, b'[' | b'{' | b']' | b'}');
        }
        false
    })
}

/// A chunked scrubber, which answers as the text does wherever its input
/// is cut.
#[derive(Debug)]
pub struct Stream(lunarlight_redact::Stream);

impl Stream {
    /// The redacted bytes that no later piece can change.
    #[must_use]
    pub fn push(&mut self, piece: &[u8]) -> Vec<u8> {
        self.0.push(piece)
    }

    /// The rest.
    #[must_use]
    pub fn finish(&mut self) -> Vec<u8> {
        self.0.finish()
    }

    /// What was removed so far, by rule, as JSON.
    #[must_use]
    pub fn report(&self) -> String {
        written(self.0.report())
    }
}

/// What looks for known secrets, however a text writes them.
///
/// The gate is the engine's own, which shares no code with the redactor.
/// What it checks is answered as text: the proof that a text was checked is
/// the package's, which only its own gate makes.
#[derive(Debug, Clone)]
pub struct Gate(lunarlight_redact::Gate);

impl Gate {
    /// A gate for each of `secrets`. A blank one is left out: it is in
    /// every text.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where a value is not UTF-8, and of
    /// kind `known` where they are too many, or too long, to be looked for
    /// at once.
    pub fn new(secrets: &[&Secret]) -> Result<Self, Failure> {
        let held = secrets
            .iter()
            .map(|secret| secret.text())
            .collect::<Result<Vec<_>, _>>()?;
        lunarlight_redact::Gate::new(&held)
            .map(Self)
            .map_err(failed)
    }

    /// Whether `text` holds a secret, however it is written in it.
    #[must_use]
    pub fn finds(&self, text: &[u8]) -> bool {
        self.0.finds(text)
    }

    /// `text`, where it holds no secret.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `leak` where it holds one. The message names
    /// none.
    pub fn check(&self, text: &str) -> Result<String, Failure> {
        self.0
            .check(text)
            .map(lunarlight_redact::Checked::into_string)
            .map_err(|leak| Failure::new(leak.kind(), leak))
    }

    /// `text` redacted by `redactor`, where what is left holds no secret.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `leak` where it holds one all the same.
    pub fn redacted(&self, redactor: &Redactor, text: &str) -> Result<String, Failure> {
        self.0
            .redacted(&redactor.0, text)
            .map(lunarlight_redact::Checked::into_string)
            .map_err(|leak| Failure::new(leak.kind(), leak))
    }
}

/// Which values are held to their shape alone.
#[derive(Debug, Clone)]
pub struct Alike(lunarlight_redact::Alike);

impl Alike {
    /// Every value held to itself, but a UUID where `uuids`, a text of each
    /// number of hexadecimal digits in `hex`, and an RFC 3339 moment where
    /// `moments`, each to its shape.
    #[must_use]
    pub fn new(uuids: bool, hex: &[u32], moments: bool) -> Self {
        let mut alike = lunarlight_redact::Alike::exact();
        if uuids {
            alike = alike.uuids();
        }
        for &digits in hex {
            // A length no text has is a shape nothing takes.
            if let Ok(digits) = usize::try_from(digits) {
                alike = alike.hex(digits);
            }
        }
        if moments {
            alike = alike.moments();
        }
        Self(alike)
    }

    /// The pointers of the first difference of the JSON `taken` from the
    /// JSON `held`, as a JSON list, or `null` where they are alike. Each key
    /// the rules that ship would change is withheld in them, as the crate's
    /// `Difference` holds it.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where either is not JSON, or nests
    /// lists and objects deeper than the engine's JSON reader reads: the
    /// package compares such a value with its own code.
    pub fn difference(&self, held: &str, taken: &str) -> Result<String, Failure> {
        let held: Value = read(held)?;
        let taken: Value = read(taken)?;
        let pointers = self
            .0
            .difference(&held, &taken)
            .map(|difference| difference.pointers().to_vec());
        Ok(written(&pointers))
    }
}

/// Values learned while the process runs, removed by the redactor it hands
/// out. Every method that sets something answers with the same values, so
/// calls chain as they do in the packages.
///
/// What is set is set for every handle of the values, and settled by the
/// first value learned, or by the first thing asked of what is held but
/// [`Learned::many`]: a margin or a clock set later would change what the
/// others let go, so it is refused, as a request of the caller's.
#[derive(Debug, Clone)]
pub struct Learned(Arc<Mutex<Stage>>);

/// Whether how the values are held may still be set.
#[derive(Debug)]
enum Stage {
    /// It may: no value is learned and nothing is asked of them.
    Setting(Box<LearnedBuilder>),
    /// It is settled.
    Learning(lunarlight_redact::Learned),
}

impl Learned {
    /// Values learned for a redactor of `rules`, each value they know the
    /// one at its place in `secrets`, none learned yet, each left alone
    /// where it is shorter than `shortest` characters.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `pattern` for a shape that cannot be made, and
    /// of kind `request` where `rules` is not JSON of the shape above,
    /// names a value it was not handed, or `shortest` is 0. A marker the
    /// redactor cannot have is refused when one is asked for, as the engine
    /// refuses it.
    pub fn new(rules: &str, shortest: u32, secrets: &[&Secret]) -> Result<Self, Failure> {
        let shortest = counted(shortest, "the shortest value")?;
        let learned = lunarlight_redact::Learned::builder(builder(rules, secrets)?, shortest);
        Ok(Self(Arc::new(Mutex::new(Stage::Setting(Box::new(
            learned,
        ))))))
    }

    /// The stage they are at, by a lock held for no call of the host's: a
    /// clock is read after it is let go of.
    fn stage(&self) -> MutexGuard<'_, Stage> {
        // A panic while the lock was held leaves one stage or the other
        // whole, so the lock is taken all the same.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The same values, held as `with` makes of how they were.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where that is settled.
    fn set(&self, with: impl FnOnce(LearnedBuilder) -> LearnedBuilder) -> Result<Self, Failure> {
        match &mut *self.stage() {
            Stage::Setting(held) => **held = with(held.as_ref().clone()),
            Stage::Learning(_) => {
                return Err(Failure::new(
                    Failure::REQUEST,
                    "how the values are held is set before the first is learned",
                ));
            }
        }
        Ok(self.clone())
    }

    /// The values to learn or to ask, how they are held settled from here
    /// on.
    fn learning(&self) -> lunarlight_redact::Learned {
        let mut stage = self.stage();
        let learned = match &*stage {
            Stage::Setting(held) => held.as_ref().clone().build(),
            Stage::Learning(learned) => learned.clone(),
        };
        *stage = Stage::Learning(learned.clone());
        learned
    }

    /// The same, letting go of a value by the host's clock, which `now`
    /// reads: the milliseconds since the Unix epoch, as a host's date gives
    /// them. A clock that cannot be read answers `NaN`, which is the first
    /// instant there is, at which no value is let go.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where how they are held is settled.
    pub fn timed(&self, now: impl Fn() -> f64 + Send + Sync + 'static) -> Result<Self, Failure> {
        self.set(|held| held.timed(Read(now)))
    }

    /// The same, letting go of a value by the time the host tells `told`,
    /// for a host that cannot be called back.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where how they are held is settled.
    pub fn told(&self, told: &Told) -> Result<Self, Failure> {
        let told = told.clone();
        self.timed(move || told.now())
    }

    /// The same, holding a value `seconds` past its expiry.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `seconds` is no duration, or
    /// how they are held is settled.
    pub fn margin(&self, seconds: f64) -> Result<Self, Failure> {
        let margin = self::seconds(seconds)?;
        self.set(|held| held.margin(margin))
    }

    /// The same, holding a value that was only sent for `seconds`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `seconds` is no duration, or
    /// how they are held is settled.
    pub fn retained(&self, seconds: f64) -> Result<Self, Failure> {
        let retained = self::seconds(seconds)?;
        self.set(|held| held.retained(retained))
    }

    /// The same, taking `many` values for many.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `many` is 0, or how they are
    /// held is settled.
    pub fn crowded_past(&self, many: u32) -> Result<Self, Failure> {
        let many = counted(many, "how many are many")?;
        self.set(|held| held.crowded_past(many))
    }

    /// The same, removing each value in every spelling as well.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where how they are held is settled.
    pub fn spelled(&self) -> Result<Self, Failure> {
        self.set(LearnedBuilder::spelled)
    }

    /// The secret `secret`, reported under its name, held for as long as
    /// the process runs, or as [`Learned::keep_until`] holds it where it
    /// carries when it expires.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where its value is not UTF-8. It
    /// quotes nothing of it.
    pub fn keep(&self, secret: &Secret) -> Result<(), Failure> {
        let secret = secret.text()?;
        self.learning().keep(&secret);
        Ok(())
    }

    /// The secret `secret`, which expires `expires` milliseconds after the
    /// Unix epoch, held until it can no longer be valid. An invalid date's
    /// time, `NaN`, is held for as long as the process runs.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where its value is not UTF-8.
    pub fn keep_until(&self, secret: &Secret, expires: f64) -> Result<(), Failure> {
        let secret = secret.text()?;
        self.learning()
            .keep_until(&secret, instant(expires, Timestamp::MAX));
        Ok(())
    }

    /// Every secret of the text `text` held until it can no longer be
    /// valid: a text as the `secret` module writes one, its pieces
    /// `{ "plain": text }` and `{ "secret": <place> }`, each secret the one
    /// at its place in `secrets`. One that carries when it expires is held
    /// as [`Learned::keep_until`] holds it, any other for the time retained.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `text` is not of that shape,
    /// or names a secret it was not handed or one whose value is not
    /// UTF-8. It quotes nothing of it.
    pub fn sent(&self, text: &str, secrets: &[&Secret]) -> Result<(), Failure> {
        let written: Written = read(text)?;
        let text = self::text(written, secrets)?;
        self.learning().sent(&text);
        Ok(())
    }

    /// How many values are many: the count `crowded_past` set, or the
    /// crate's own, for a host to warn as it nears it. It settles nothing,
    /// as it asks of how they are held alone.
    #[must_use]
    pub fn many(&self) -> usize {
        match &*self.stage() {
            Stage::Setting(held) => held.many(),
            Stage::Learning(learned) => learned.many(),
        }
        .get()
    }

    /// How many values are held, where more are held than are many, told
    /// once each time it becomes so.
    #[must_use]
    pub fn crowded(&self) -> Option<usize> {
        self.learning().crowded()
    }

    /// A redactor of the rules and every value held now.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `marker` or `known`: write nothing then.
    pub fn redactor(&self) -> Result<Redactor, Failure> {
        self.learning().redactor().map(Redactor).map_err(failed)
    }

    /// A gate for every value held now of at least the shortest length.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `known`.
    pub fn gate(&self) -> Result<Gate, Failure> {
        self.learning().gate().map(Gate).map_err(failed)
    }
}

/// The host's clock, read through the function a host hands over.
pub(crate) struct Read<F>(pub(crate) F);

impl<F: Fn() -> f64 + Send + Sync> Clock for Read<F> {
    fn now(&self) -> Timestamp {
        instant((self.0)(), Timestamp::MIN)
    }
}

/// `count` as a count above 0.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is 0, which says what `what` is.
fn counted(count: u32, what: &str) -> Result<NonZeroUsize, Failure> {
    usize::try_from(count)
        .ok()
        .and_then(NonZeroUsize::new)
        .ok_or_else(|| Failure::new(Failure::REQUEST, format_args!("{what} is 0")))
}

/// `seconds` as a duration, to the nanosecond.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is no number, or is longer than
/// a duration can be. The message is the surface's own: saying jiff's would
/// carry the words of every error jiff has into every build of it.
fn seconds(seconds: f64) -> Result<SignedDuration, Failure> {
    SignedDuration::try_from_secs_f64(seconds).map_err(|_| {
        Failure::new(
            Failure::REQUEST,
            "the seconds are no duration: not a number, or past what one holds",
        )
    })
}

/// What a refusal a host makes itself is about, as JSON describes it:
/// `{ "marker" }`, or `{ "name", "reason" }` of a shape's pattern.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct About {
    #[serde(default)]
    marker: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    reason: String,
}

/// The refusal of `kind` about what `about` describes, `{ "marker" }` or
/// `{ "name", "reason" }` as JSON, as the engine tells it: the same kind,
/// message and detail, for a host that makes one itself, as a PHP caller
/// constructs one. Its kind is `marker`, `pattern`, `known`, `replacement` or `marker_key`,
/// of rules that cannot be made; `too_many`, of a value with more values
/// than are read; or `leak`, of a text that holds a known secret.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where the engine has no refusal of
/// `kind`, or where `about` is not JSON of that shape.
pub fn refused(kind: &str, about: &str) -> Result<Failure, Failure> {
    let About {
        marker,
        name,
        reason,
    } = read(about)?;
    Ok(match kind {
        "marker" => failed(RuleError::Marker { marker }),
        "pattern" => failed(RuleError::Pattern { name, reason }),
        "known" => failed(RuleError::Known),
        "replacement" => failed(RuleError::Replacement),
        "marker_key" => failed(RuleError::MarkerKey),
        "too_many" => Failure::new(TooMany.kind(), TooMany),
        "leak" => Failure::new(Leak.kind(), Leak),
        _ => {
            return Err(Failure::new(
                Failure::REQUEST,
                "the engine refuses no rule and no text for a reason of that name",
            ));
        }
    })
}

mod keys;
mod reference;
mod spelling;
mod told;
pub mod written;

pub use keys::holds;
pub use reference::{REFERENCE_MOST_BYTES, REFERENCE_MOST_WORD_BYTES, is_reference};
pub use spelling::{spelled, spellings};
pub use told::Told;

#[cfg(test)]
mod tests;
