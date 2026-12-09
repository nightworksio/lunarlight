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
//!   "keys": { "sets": ["credentials"], "named": [], "holding": [], "ending": [] },
//!   "shapes": [{ "name": "acme", "pattern": "acme_[a-z]{8}", "proof": "acme_abcdefgh" }],
//!   "known": [{ "value": "hunter2", "name": "DATABASE" }] }
//! ```
//!
//! A [`Redactor`] is made once from its rules and asked of every text, a
//! value written as JSON, or a [`Stream`] of bytes. A [`Gate`] answers
//! whether a text holds a known secret, however it is written, an
//! [`Alike`] where two values differ but for their shape, and [`Learned`]
//! holds the values learned while the process runs, letting go of each by a
//! clock: one the host reads when it is asked, or a [`Told`] the host sets.

use std::borrow::Cow;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_redact::{Builder, Keys, MOST_DEPTH, Report, RuleError, Shape, Spelling};
use lunarlight_secret::{Secret, SecretText};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, read, written};

/// The rules of a redactor, as JSON gives them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    marker: Option<String>,
    keys: Option<GivenKeys>,
    shapes: Option<Vec<GivenShape>>,
    #[serde(default)]
    known: Vec<Known>,
}

/// The keys whose values are removed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GivenKeys {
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

/// A shape, with the text that proves its pattern can match.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GivenShape {
    name: String,
    pattern: String,
    proof: Option<String>,
}

/// A value this process holds, and the name it is reported under.
///
/// `Deserialize` is derived for the value, which is held as a secret as soon
/// as it is read and never written out.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Known {
    value: String,
    name: Option<String>,
}

/// A piece of a text that was sent: as it is, or a secret.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Piece {
    Plain(String),
    Secret(Known),
}

impl From<Known> for Secret<String> {
    fn from(Known { value, name }: Known) -> Self {
        match name {
            Some(name) => Self::named(name, value),
            None => Self::new(value),
        }
    }
}

/// The rules `rules` describe, before a redactor is made of them: a marker
/// it cannot have is refused only then.
fn builder(rules: &str) -> Result<Builder, Failure> {
    let rules: Rules = read(rules)?;
    let mut builder = lunarlight_redact::Redactor::builder();
    if let Some(marker) = &rules.marker {
        builder = builder.marker(marker);
    }
    if let Some(sets) = &rules.keys {
        builder = builder.keys(keys(sets));
    }
    if let Some(patterns) = rules.shapes {
        let shapes = patterns.into_iter().map(shape).collect::<Result<_, _>>();
        builder = builder.shapes(shapes.map_err(failed)?);
    }
    let known = rules.known.into_iter().map(Secret::from);
    Ok(builder.known(known.collect()))
}

fn keys(given: &GivenKeys) -> Keys {
    given
        .sets
        .iter()
        .fold(Keys::none(), |keys, set| {
            keys.and(match set {
                Set::Credentials => Keys::credentials(),
                Set::PrivateContent => Keys::private_content(),
                Set::Settings => Keys::settings(),
            })
        })
        .named(&words(&given.named))
        .holding(&words(&given.holding))
        .ending(&words(&given.ending))
}

fn words(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}

fn shape(given: GivenShape) -> Result<Shape, RuleError> {
    let shape = Shape::new(&given.name, &given.pattern)?;
    match given.proof {
        Some(proof) => shape.proven_by(&proof),
        None => Ok(shape),
    }
}

/// `error` as the host is told it, by its kind.
fn failed(error: RuleError) -> Failure {
    Failure::new(error.kind(), error)
}

/// A redactor, made once from its rules and used for every text.
#[derive(Debug, Clone)]
pub struct Redactor(lunarlight_redact::Redactor);

impl Redactor {
    /// The redactor `rules` describe.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the kind of the `RuleError`, `marker` or `pattern`,
    /// or of kind `request` where `rules` is not JSON of the shape above.
    pub fn new(rules: &str) -> Result<Self, Failure> {
        builder(rules)?.build().map(Self).map_err(failed)
    }

    /// `text` without what the rules match, and the report:
    /// `{ "text", "report" }`.
    #[must_use]
    pub fn text(&self, text: &str) -> String {
        let mut report = Report::default();
        let text = self.0.text_reported(text, &mut report);
        written(&json!({ "text": text, "report": report }))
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
    /// A gate for `secrets`, a JSON list of texts. A blank one is left out:
    /// it is in every text.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `secrets` is not a list of
    /// texts, and of kind `known` where they are too many, or too long, to
    /// be looked for at once.
    pub fn new(secrets: &str) -> Result<Self, Failure> {
        let given: Vec<String> = read(secrets)?;
        let secrets: Vec<Secret<String>> = given.into_iter().map(Secret::new).collect();
        lunarlight_redact::Gate::new(&secrets)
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

/// Values learned while the process runs, removed by the redactor it hands
/// out. Every method that sets something answers with the same values, so
/// calls chain as they do in the packages.
#[derive(Debug, Clone)]
pub struct Learned(lunarlight_redact::Learned);

impl Learned {
    /// Values learned for a redactor of `rules`, none of them yet, each
    /// left alone where it is shorter than `shortest` characters.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `pattern` for a shape that cannot be made, and
    /// of kind `request` where `rules` is not JSON of the shape above or
    /// `shortest` is 0. A marker the redactor cannot have is refused when
    /// one is asked for, as the engine refuses it.
    pub fn new(rules: &str, shortest: u32) -> Result<Self, Failure> {
        let shortest = counted(shortest, "the shortest value")?;
        Ok(Self(lunarlight_redact::Learned::new(
            builder(rules)?,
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

    /// The secret `secret`, `{ "value", "name" }` as JSON, held for as long
    /// as the process runs.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `secret` is not of that shape.
    /// It quotes nothing of it.
    pub fn keep(&self, secret: &str) -> Result<(), Failure> {
        self.0.keep(&self::secret(secret)?);
        Ok(())
    }

    /// The secret `secret`, which expires `expires` milliseconds after the
    /// Unix epoch, held until it can no longer be valid. An invalid date's
    /// time, `NaN`, is held for as long as the process runs.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `secret` is not of that shape.
    pub fn keep_until(&self, secret: &str, expires: f64) -> Result<(), Failure> {
        let secret = self::secret(secret)?;
        self.0.keep_until(&secret, instant(expires, Timestamp::MAX));
        Ok(())
    }

    /// Every secret of the text `text` held until it can no longer be
    /// valid: a JSON list of `{ "plain": text }` and
    /// `{ "secret": { "value", "name" } }`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `text` is not of that shape.
    /// It quotes nothing of it.
    pub fn sent(&self, text: &str) -> Result<(), Failure> {
        let pieces: Vec<Piece> = read(text)?;
        let text = pieces
            .into_iter()
            .fold(SecretText::default(), |text, piece| match piece {
                Piece::Plain(plain) => text.then(plain),
                Piece::Secret(secret) => text.then_secret(secret.into()),
            });
        self.0.sent(&text);
        Ok(())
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
struct Read<F>(F);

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

/// The instant `millis` milliseconds after the Unix epoch, as a host's
/// date gives it, or the first or the last there is where it is before or
/// after every one. An invalid date's time, `NaN`, is `unread`: what is safe
/// depends on what the instant is for.
#[must_use]
fn instant(millis: f64, unread: Timestamp) -> Timestamp {
    if millis.is_nan() {
        return unread;
    }
    SignedDuration::try_from_secs_f64(millis / 1000.0)
        .ok()
        .and_then(|since| Timestamp::UNIX_EPOCH.checked_add(since).ok())
        .unwrap_or(if millis < 0.0 {
            Timestamp::MIN
        } else {
            Timestamp::MAX
        })
}

/// The secret `given` holds, `{ "value", "name" }` as a known value is.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is not JSON of that shape. The
/// failure quotes nothing of it.
fn secret(given: &str) -> Result<Secret<String>, Failure> {
    read::<Known>(given).map(Secret::from)
}

/// `value` in the spelling named `spelling`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` for a spelling there is not.
pub fn spelled(spelling: &str, value: &str) -> Result<String, Failure> {
    Spelling::ALL
        .into_iter()
        .find(|each| each.name() == spelling)
        .map(|each| each.of(value))
        .ok_or_else(|| {
            Failure::new(
                Failure::REQUEST,
                format_args!("there is no spelling {spelling}"),
            )
        })
}

/// `value` in every spelling, each text once, and each also in lower case
/// and in upper case where `either_case`, as a JSON list. A blank value has
/// none.
#[must_use]
pub fn spellings(value: &str, either_case: bool) -> String {
    let secret = Secret::new(value.to_owned());
    let spelled = if either_case {
        lunarlight_redact::spellings_in_either_case(&secret)
    } else {
        lunarlight_redact::spellings(&secret)
    };
    let texts: Vec<&String> = spelled.iter().map(Secret::expose).collect();
    written(&texts)
}

#[cfg(test)]
mod tests;
