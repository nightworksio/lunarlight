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
//!   "references": { "named": ["secret"] },
//!   "handed": [2] }
//! ```
//!
//! `known` names values this process holds, each the place of a secret
//! handle among those the call is handed, as the `secret` module says, and
//! reported under the secret's name: a value a redactor is told of crosses
//! as text nowhere, and neither does one the values learned keep, nor one a
//! gate looks for. With `named_known`, each is written as
//! `[REDACTED:NAME]` where its name can be shown, as
//! `lunarlight_redact::Builder::named_known` says.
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
//! or the shape's `name` and the `reason`.
//!
//! A [`Redactor`] is made once from its rules and asked of every text, a
//! value written as JSON, or a [`Stream`] of bytes. A [`Gate`] answers
//! whether a text holds a known secret, however it is written, an
//! [`Alike`] where two values differ but for their shape, and [`Learned`]
//! holds the values learned while the process runs, letting go of each by a
//! clock: one the host reads when it is asked, or a [`Told`] the host sets.

use std::borrow::Cow;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_redact::{
    Builder, Checksum, Keys, Leak, MOST_DEPTH, Report, RuleError, Shape, Spelling, TooMany,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, read, written};
use crate::secret::{Secret, Written, instant, text, whole};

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
    marker: Option<String>,
    #[serde(default)]
    named_known: bool,
    keys: Option<GivenKeys>,
    shapes: Option<Vec<Given>>,
    #[serde(default)]
    known: Vec<usize>,
    references: Option<GivenKeys>,
    #[serde(default)]
    handed: Vec<usize>,
}

/// Why rules that hand a value are refused where no redactor is made of
/// them alone.
const HANDS: &str =
    "values handed are a redactor's alone: hand them to the redactor that shows them";

/// The keys whose values are removed: the sets and the words, or pieces in
/// an order of their own.
#[derive(Deserialize)]
#[serde(untagged)]
enum GivenKeys {
    Words(Words),
    Pieces(Vec<KeyPiece>),
}

/// One piece of keys put together in order.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum KeyPiece {
    Set(Set),
    Named(Vec<String>),
    Holding(Vec<String>),
    Ending(Vec<String>),
}

/// The sets of keys, and the words of keys of one's own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Words {
    #[serde(default)]
    sets: Vec<Set>,
    #[serde(default)]
    named: Vec<String>,
    #[serde(default)]
    holding: Vec<String>,
    #[serde(default)]
    ending: Vec<String>,
}

/// A set of keys that ships.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Set {
    Credentials,
    PrivateContent,
    Settings,
}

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
    proof: Option<String>,
    checksum: Option<String>,
}

/// The rules `rules` describe, each value they know the one at its place
/// in `secrets`, before a redactor is made of them: a marker it cannot have
/// is refused only then.
fn builder(rules: &str, secrets: &[&Secret]) -> Result<Builder, Failure> {
    let rules: Rules = read(rules)?;
    if rules.hands() {
        return Err(Failure::new(Failure::REQUEST, HANDS));
    }
    built(rules, secrets)
}

impl Rules {
    /// Whether they know values: a cassette's scrub is told of each as a
    /// secret handle, so its rules know none, and hand none.
    #[cfg(feature = "cassette")]
    pub(crate) const fn knows(&self) -> bool {
        !self.known.is_empty() || self.hands()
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
/// at, or a value the call was not handed or that is not UTF-8.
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
    let known = rules.known.into_iter().map(|place| whole(secrets, place));
    Ok(builder.known(known.collect::<Result<_, _>>()?))
}

fn keys(given: &GivenKeys) -> Keys {
    match given {
        GivenKeys::Words(given) => given
            .sets
            .iter()
            .fold(Keys::none(), |keys, set| keys.and(set.keys()))
            .named(&words(&given.named))
            .holding(&words(&given.holding))
            .ending(&words(&given.ending)),
        GivenKeys::Pieces(pieces) => pieces.iter().fold(Keys::none(), |keys, piece| match piece {
            KeyPiece::Set(set) => keys.and(set.keys()),
            KeyPiece::Named(names) => keys.named(&words(names)),
            KeyPiece::Holding(held) => keys.holding(&words(held)),
            KeyPiece::Ending(endings) => keys.ending(&words(endings)),
        }),
    }
}

impl Set {
    fn keys(self) -> Keys {
        match self {
            Self::Credentials => Keys::credentials(),
            Self::PrivateContent => Keys::private_content(),
            Self::Settings => Keys::settings(),
        }
    }
}

fn words(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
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
    let shape = match given.proof {
        Some(proof) => shape.proven_by(&proof).map_err(failed)?,
        None => shape,
    };
    Ok(match checksum {
        Some(checksum) => shape.checked_by(checksum),
        None => shape,
    })
}

/// The refusal of a checksum called `name`, which there is none of.
fn unknown_checksum(name: &str) -> Failure {
    match Checksum::nearest(name) {
        Some(meant) => Failure::new(
            Failure::REQUEST,
            format_args!(
                "there is no checksum {name}; the nearest is {}",
                meant.name()
            ),
        ),
        None => Failure::new(
            Failure::REQUEST,
            format_args!("there is no checksum {name}"),
        ),
    }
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
    /// A [`Failure`] of the kind of the `RuleError`, `marker` or `pattern`,
    /// or of kind `request` where `rules` is not JSON of the shape above or
    /// names a value it was not handed.
    pub fn new(rules: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let mut rules: Rules = read(rules)?;
        let handed = std::mem::take(&mut rules.handed)
            .into_iter()
            .map(|place| whole(secrets, place))
            .collect::<Result<Vec<_>, _>>()?;
        let redactor = built(rules, secrets)?.build().map_err(failed)?;
        redactor.handing(&handed).map(Self).map_err(failed)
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

    /// What [`text`](Self::text) takes out of `text`, as a JSON list of
    /// texts: what each marker it writes stands for, in their order. A
    /// marker that was in `text` already is none of them.
    #[must_use]
    pub fn taken(&self, text: &str) -> String {
        let taken = self.0.taken(text).into_iter();
        let taken: Vec<String> = taken.map(|value| value.expose().clone()).collect();
        written(&json!(taken))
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
    /// JSON `held`, as a JSON list, or `null` where they are alike.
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

/// Each of `pointers`, those of a difference, with each reference token
/// that the rules that ship change, read as the key it names, written as
/// the marker. A map may be keyed by the very token it is about, and a
/// host that shows a difference shows it wherever the values cannot be.
#[must_use]
pub fn withheld_pointers(pointers: &[String]) -> Vec<String> {
    static STANDARD: OnceLock<Option<Redactor>> = OnceLock::new();
    let standard = STANDARD.get_or_init(|| Redactor::new("{}", &[]).ok());
    let kept = |token: &str| {
        let key = token.replace("~1", "/").replace("~0", "~");
        // A redactor that could not be made keeps no key.
        standard.as_ref().is_some_and(|it| it.0.text(&key) == key)
    };
    pointers
        .iter()
        .map(|pointer| {
            let tokens = pointer.split('/');
            let tokens = tokens.map(|token| {
                if token.is_empty() || kept(token) {
                    token
                } else {
                    MARKER
                }
            });
            tokens.collect::<Vec<_>>().join("/")
        })
        .collect()
}

/// Values learned while the process runs, removed by the redactor it hands
/// out. Every method that sets something answers with the same values, so
/// calls chain as they do in the packages.
#[derive(Debug, Clone)]
pub struct Learned(lunarlight_redact::Learned);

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
        Ok(Self(lunarlight_redact::Learned::new(
            builder(rules, secrets)?,
            shortest,
        )))
    }

    /// The same, letting go of a value by the host's clock, which `now`
    /// reads: the milliseconds since the Unix epoch, as a host's date gives
    /// them. A clock that cannot be read answers `NaN`, which is the first
    /// instant there is, at which no value is let go.
    #[must_use]
    pub fn timed(&self, now: impl Fn() -> f64 + Send + Sync + 'static) -> Self {
        Self(self.0.clone().timed(Read(now)))
    }

    /// The same, letting go of a value by the time the host tells `told`,
    /// for a host that cannot be called back.
    #[must_use]
    pub fn told(&self, told: &Told) -> Self {
        let told = told.clone();
        self.timed(move || told.now())
    }

    /// The same, holding a value `seconds` past its expiry.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `seconds` is no duration.
    pub fn margin(&self, seconds: f64) -> Result<Self, Failure> {
        Ok(Self(self.0.clone().margin(self::seconds(seconds)?)))
    }

    /// The same, holding a value that was only sent for `seconds`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `seconds` is no duration.
    pub fn retained(&self, seconds: f64) -> Result<Self, Failure> {
        Ok(Self(self.0.clone().retained(self::seconds(seconds)?)))
    }

    /// The same, taking `many` values for many.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `many` is 0.
    pub fn crowded_past(&self, many: u32) -> Result<Self, Failure> {
        let many = counted(many, "how many are many")?;
        Ok(Self(self.0.clone().crowded_past(many)))
    }

    /// The same, removing each value in every spelling as well.
    #[must_use]
    pub fn spelled(&self) -> Self {
        Self(self.0.clone().spelled())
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
        self.0.keep(&secret.text()?);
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
        self.0
            .keep_until(&secret.text()?, instant(expires, Timestamp::MAX));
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
        self.0.sent(&self::text(written, secrets)?);
        Ok(())
    }

    /// How many values are many: the count `crowded_past` set, or the
    /// crate's own, for a host to warn as it nears it.
    #[must_use]
    pub fn many(&self) -> usize {
        self.0.many().get()
    }

    /// How many values are held, where more are held than are many, told
    /// once each time it becomes so.
    #[must_use]
    pub fn crowded(&self) -> Option<usize> {
        self.0.crowded()
    }

    /// A redactor of the rules and every value held now.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `marker` or `known`: write nothing then.
    pub fn redactor(&self) -> Result<Redactor, Failure> {
        self.0.redactor().map(Redactor).map_err(failed)
    }

    /// A gate for every value held now of at least the shortest length.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `known`.
    pub fn gate(&self) -> Result<Gate, Failure> {
        self.0.gate().map(Gate).map_err(failed)
    }
}

/// The host's clock, read through the function a host hands over.
pub(crate) struct Read<F>(pub(crate) F);

impl<F: Fn() -> f64 + Send + Sync> Clock for Read<F> {
    fn now(&self) -> Timestamp {
        instant((self.0)(), Timestamp::MIN)
    }
}

/// A clock the host tells the time, for a host that cannot be called back:
/// it sets the time before it calls in, and every clone tells the same.
/// Until it is set it tells the first instant there is, at which no value
/// is let go.
#[derive(Debug, Clone)]
pub struct Told(Arc<AtomicU64>);

impl Default for Told {
    fn default() -> Self {
        Self(Arc::new(AtomicU64::new(f64::NAN.to_bits())))
    }
}

impl Told {
    /// A clock that has not been told the time.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Tells it the time, `millis` milliseconds after the Unix epoch.
    pub fn set(&self, millis: f64) {
        self.0.store(millis.to_bits(), Ordering::Relaxed);
    }

    /// The time it was told last, in milliseconds after the Unix epoch, or
    /// `NaN` where it was told none.
    #[must_use]
    pub fn now(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Relaxed))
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

/// `value` in the spelling named `spelling`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for a spelling there is not, which
/// names the one it most likely meant where one is near it.
pub fn spelled(spelling: &str, value: &str) -> Result<String, Failure> {
    Spelling::named(spelling)
        .map(|named| named.of(value))
        .ok_or_else(|| match Spelling::nearest(spelling) {
            Some(meant) => Failure::new(
                Failure::REQUEST,
                format_args!(
                    "there is no spelling {spelling}; did you mean {}?",
                    meant.name()
                ),
            ),
            None => Failure::new(
                Failure::REQUEST,
                format_args!("there is no spelling {spelling}"),
            ),
        })
}

/// `value` in every spelling, each text once, and each also in lower case
/// and in upper case where `either_case`, as a JSON list. A blank value has
/// none.
#[must_use]
pub fn spellings(value: &str, either_case: bool) -> String {
    let secret = lunarlight_secret::Secret::new(value.to_owned());
    let spelled = if either_case {
        lunarlight_redact::spellings_in_either_case(&secret)
    } else {
        lunarlight_redact::spellings(&secret)
    };
    let texts: Vec<&String> = spelled
        .iter()
        .map(lunarlight_secret::Secret::expose)
        .collect();
    written(&texts)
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
/// constructs one. Its kind is `marker`, `pattern` or `known`, of rules that
/// cannot be made; `too_many`, of a value with more values than are read;
/// or `leak`, of a text that holds a known secret.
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

#[cfg(test)]
mod tests;
