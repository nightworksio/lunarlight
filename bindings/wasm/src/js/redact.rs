//! `redact`: what the module exports of the engine that removes credentials
//! from text, JSON and streams, each a thin turn of what the bridge answers.

use js_sys::{Array, Date, Function, JsString, Reflect};
use lunarlight_bridge::{Failure, Instant, redact};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;

use super::{Secret, exposed, held, lent, named, texts, thrown};
use crate::time;

/// A redactor, made once from its rules and used for every text.
#[wasm_bindgen]
pub struct Redactor(redact::Redactor);

#[wasm_bindgen]
impl Redactor {
    /// The redactor `rules`, as JSON, describe, each value they know
    /// the one at its place in `values`, under the name at the same
    /// place in `names`, where it is given one.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `marker`, `pattern`, `known`, `replacement`,
    /// `marker_key` or `request`.
    #[wasm_bindgen(constructor)]
    pub fn new(rules: &str, values: Vec<String>, names: Vec<JsValue>) -> Result<Self, JsValue> {
        let secrets = held(values, names);
        let made = redact::Redactor::new(rules, &lent(&secrets));
        Ok(Self(made.map_err(thrown)?))
    }

    /// `{ "text", "report" }`, as JSON.
    #[must_use]
    pub fn text(&self, text: &str) -> String {
        self.0.text(text)
    }

    /// What `text` takes out of a text, a list of texts, each a credential
    /// handed beside any JSON, never in it.
    #[must_use]
    pub fn taken(&self, text: &str) -> Array {
        texts(&self.0.taken(text))
    }

    /// Each secret the rules find in a text, as a JSON list of
    /// `{ "rule", "offset", "line" }`.
    #[must_use]
    pub fn scan(&self, text: &str) -> String {
        self.0.scan(text)
    }

    /// The names of the known values it does not look for, as each is shorter
    /// than its rules say, as a JSON list: null for one without a name.
    #[wasm_bindgen(js_name = leftOut)]
    #[must_use]
    pub fn left_out(&self) -> String {
        self.0.left_out()
    }

    /// `{ "value", "report" }`, as JSON, of the JSON `value`.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `request` where `value` is not JSON.
    pub fn value(&self, value: &str) -> Result<String, JsValue> {
        self.0.value(value).map_err(thrown)
    }

    /// A stream, which reads lines of up to `longest_line` bytes whole.
    #[must_use]
    pub fn stream(&self, longest_line: Option<usize>) -> Stream {
        Stream(self.0.stream(longest_line))
    }
}

/// A chunked scrubber, which answers as the text does wherever its input
/// is cut.
#[wasm_bindgen]
pub struct Stream(redact::Stream);

#[wasm_bindgen]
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
        self.0.report()
    }
}

/// What looks for known secrets, however a text writes them.
#[wasm_bindgen]
pub struct Gate(redact::Gate);

#[wasm_bindgen]
impl Gate {
    /// A gate for the secrets `values`.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `known`.
    #[wasm_bindgen(constructor)]
    pub fn new(values: Vec<String>) -> Result<Self, JsValue> {
        let secrets = held(values, Vec::new());
        let made = redact::Gate::new(&lent(&secrets));
        Ok(Self(made.map_err(thrown)?))
    }

    /// Whether `text` holds a secret, however it is written in it.
    #[must_use]
    pub fn finds(&self, text: &[u8]) -> bool {
        self.0.finds(text)
    }
}

/// Which values are held to their shape alone.
#[wasm_bindgen]
pub struct Alike(redact::Alike);

#[wasm_bindgen]
impl Alike {
    /// Every value held to itself, but a UUID where `uuids`, a text of
    /// each number of hexadecimal digits in `hex`, and an RFC 3339
    /// moment where `moments`, each to its shape.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(uuids: bool, hex: &[u32], moments: bool) -> Self {
        Self(redact::Alike::new(uuids, hex, moments))
    }

    /// The pointers of the first difference of the JSON `taken` from the
    /// JSON `held`, as JSON, or `null`.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `request` where either is no JSON it reads.
    pub fn difference(&self, held: &str, taken: &str) -> Result<String, JsValue> {
        self.0.difference(held, taken).map_err(thrown)
    }
}

/// Values learned while the process runs, removed by the redactor it
/// hands out. Every method that sets something answers with the same
/// values, so calls chain as they do in the package, and throws an `Error` of
/// kind `request` once a value is learned.
#[wasm_bindgen]
pub struct Learned(redact::Learned);

#[wasm_bindgen]
impl Learned {
    /// Values learned for a redactor of `rules`, as JSON, each value
    /// they know handed as a redactor's is, each value learned left
    /// alone where it is shorter than `shortest` characters.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `pattern`, `marker_key` or `request`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        rules: &str,
        shortest: u32,
        values: Vec<String>,
        names: Vec<JsValue>,
    ) -> Result<Self, JsValue> {
        let secrets = held(values, names);
        let made = redact::Learned::new(rules, shortest, &lent(&secrets));
        Ok(Self(made.map_err(thrown)?))
    }

    /// The same, letting go of a value by the host's `clock`, an object
    /// whose `now()` gives a `Date`. Nothing is let go of by one that cannot
    /// be read, or that tells a time past every instant.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `request` once a value is learned.
    pub fn timed(&self, clock: JsValue) -> Result<Self, JsValue> {
        let clock = SendWrapper::new(clock);
        let timed = self.0.timed(move || read(&clock).and_then(time::told));
        timed.map(Self).map_err(thrown)
    }

    /// The same, holding a value `seconds` past its expiry, in whole ones.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `request` where `seconds` is no duration, one
    /// below none among them.
    pub fn margin(&self, seconds: f64) -> Result<Self, JsValue> {
        let margin = time::seconds(seconds).map_err(thrown)?;
        self.0.margin(margin).map(Self).map_err(thrown)
    }

    /// The same, holding a value that was only sent for `seconds`, in whole ones.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `request` where `seconds` is no duration, one
    /// below none among them.
    pub fn retained(&self, seconds: f64) -> Result<Self, JsValue> {
        let retained = time::seconds(seconds).map_err(thrown)?;
        self.0.retained(retained).map(Self).map_err(thrown)
    }

    /// The same, taking `many` values for many.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `request` where `many` is 0.
    #[wasm_bindgen(js_name = crowdedPast)]
    pub fn crowded_past(&self, many: u32) -> Result<Self, JsValue> {
        self.0.crowded_past(many).map(Self).map_err(thrown)
    }

    /// The same, removing each value in every spelling as well.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `request` once a value is learned.
    pub fn spelled(&self) -> Result<Self, JsValue> {
        self.0.spelled().map(Self).map_err(thrown)
    }

    /// The secret `value`, reported under `name` where it is given one,
    /// held for as long as the process runs, or until it can no longer
    /// be valid where it expires `expires` milliseconds after the Unix
    /// epoch.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `request` where `expires` is no number.
    pub fn keep(
        &self,
        value: String,
        name: Option<String>,
        expires: Option<f64>,
    ) -> Result<(), JsValue> {
        let expires = expires.map(time::until).transpose().map_err(thrown)?;
        let secret = named(value, name).with_expires_if(expires);
        self.0.keep(&secret).map_err(thrown)
    }

    /// The secret `value`, reported under `name` where it is given one,
    /// which expires `expires` milliseconds after the Unix epoch, held
    /// until it can no longer be valid.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `request` where `expires` is no number, as the time
    /// of an invalid date is.
    #[wasm_bindgen(js_name = keepUntil)]
    pub fn keep_until(
        &self,
        value: String,
        name: Option<String>,
        expires: f64,
    ) -> Result<(), JsValue> {
        let expires = time::until(expires).map_err(thrown)?;
        let secret = named(value, name);
        self.0.keep_until(&secret, expires).map_err(thrown)
    }

    /// Every secret of the text `text` held until it can no longer be
    /// valid: a JSON list of `{ "plain" }` and `{ "secret": place }`,
    /// each secret the value at its place in `values`, under the name
    /// at the same place in `names` and expiring at the milliseconds at
    /// the same place in `expires`, where it is given them.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `request` where `text` is not of that shape,
    /// or names a place it was not handed, or an expiry is no number.
    pub fn sent(
        &self,
        text: &str,
        values: Vec<String>,
        names: Vec<JsValue>,
        expires: Option<Vec<JsValue>>,
    ) -> Result<(), JsValue> {
        let expires = expires.unwrap_or_default();
        let secrets = held(values, names).into_iter().enumerate();
        let secrets = secrets
            .map(|(place, secret)| {
                let expires = expires.get(place).map_or(Ok(None), expiry)?;
                Ok(secret.with_expires_if(expires))
            })
            .collect::<Result<Vec<Secret>, Failure>>()
            .map_err(thrown)?;
        self.0.sent(text, &lent(&secrets)).map_err(thrown)
    }

    /// How many values are many, for a host to warn as it nears it.
    #[must_use]
    pub fn many(&self) -> usize {
        self.0.many()
    }

    /// How many values are held, where more are held than are many,
    /// told once each time it becomes so.
    #[must_use]
    pub fn crowded(&self) -> Option<usize> {
        self.0.crowded()
    }

    /// A redactor of the rules and every value held now.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `marker` or `known`: write nothing then.
    pub fn redactor(&self) -> Result<Redactor, JsValue> {
        self.0.redactor().map(Redactor).map_err(thrown)
    }

    /// A gate for every value held now of at least the shortest length.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `known`.
    pub fn gate(&self) -> Result<Gate, JsValue> {
        self.0.gate().map(Gate).map_err(thrown)
    }
}

/// The expiry `at` names beside a secret, or none where it is left out.
fn expiry(at: &JsValue) -> Result<Option<Instant>, Failure> {
    if at.is_undefined() || at.is_null() {
        return Ok(None);
    }
    time::until(at.as_f64().unwrap_or(f64::NAN)).map(Some)
}

/// The milliseconds since the Unix epoch that the host's clock tells: an
/// object whose `now()` gives a `Date`, or none where it cannot be read.
fn read(clock: &JsValue) -> Option<f64> {
    Reflect::get(clock, &"now".into())
        .ok()
        .and_then(|now| now.dyn_into::<Function>().ok())
        .and_then(|now| now.call0(clock).ok())
        .and_then(|date| date.dyn_into::<Date>().ok())
        .map(|date| date.get_time())
}

/// `value`, a secret under `name` where it is given one, in the spelling
/// named `spelling`, held as a secret while it is spelled.
///
/// # Errors
///
/// An `Error` of kind `request` for a spelling there is not.
#[wasm_bindgen]
pub fn spelled(spelling: &str, value: String, name: Option<String>) -> Result<JsString, JsValue> {
    let value = named(value, name);
    let spelled = redact::spelled(spelling, &value).map_err(thrown)?;
    Ok(exposed(&spelled))
}

/// `value`, a secret under `name` where it is given one, in every
/// spelling, and in either case where `either_case`, as a list of texts.
///
/// # Errors
///
/// An `Error` of kind `request`, which a text never is.
#[wasm_bindgen]
pub fn spellings(value: String, name: Option<String>, either_case: bool) -> Result<Array, JsValue> {
    let value = named(value, name);
    let spelled = redact::spellings(&value, either_case).map_err(thrown)?;
    Ok(texts(&spelled))
}

/// Whether one of `keys`, the keys of rules as JSON, is `name`: whether that
/// name alone says that what is under it is to be removed.
///
/// # Errors
///
/// An `Error` of kind `request` for keys that are not of the form of keys.
#[wasm_bindgen(js_name = holdsKey)]
pub fn holds_key(keys: &str, name: &str) -> Result<bool, JsValue> {
    redact::holds(keys, name).map_err(thrown)
}

/// Whether `name`, the bytes of a text's UTF-8, is plainly the name of a
/// secret and no secret, one a redactor leaves as a reference.
#[wasm_bindgen(js_name = isReference)]
#[must_use]
pub fn is_reference(name: &[u8]) -> bool {
    redact::is_reference(name)
}
