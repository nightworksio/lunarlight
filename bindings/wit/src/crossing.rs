//! What every interface shares: a value of the world's types written as the
//! JSON the bridge reads, the secrets it holds lent beside it, and what the
//! bridge answers read back.

use std::rc::Rc;

use lunarlight_bridge::{Failure, secret};
use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value, json};

use crate::bindings::exports::nightworksio::lunarlight::said::Said;
use crate::bindings::exports::nightworksio::lunarlight::secret::{Secret, SecretBorrow};
use crate::bindings::exports::nightworksio::lunarlight::time::Instant;
use crate::placed::Places;
pub(crate) use crate::quiet::quiet;
use crate::secret::Held;

thread_local! {
    /// The secrets of the value being written, or of the answer being read,
    /// each at the place the JSON names it by.
    static PLACED: Places<secret::Secret> = const { Places::new() };
}

/// As deep as a request is written. The bridge reads none as deep as this,
/// and refuses it: written all the same, a deeper one would exhaust the
/// component's stack, and the trap would end the instance.
pub(crate) const MOST_DEPTH: usize = 128;

/// The instant a call is handed.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where its milliseconds are none.
pub(crate) fn instant(handed: Instant) -> Result<lunarlight_bridge::Instant, Failure> {
    lunarlight_bridge::Instant::of(handed.milliseconds)
}

/// The instant the bridge answered.
pub(crate) const fn answered_instant(answered: lunarlight_bridge::Instant) -> Instant {
    Instant {
        milliseconds: answered.milliseconds(),
    }
}

/// A secret is written as its place among those the call lends.
impl Serialize for SecretBorrow<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let held = Rc::clone(&self.get::<Held>().0);
        let place = PLACED.with(|placed| placed.place(held));
        place.serialize(serializer)
    }
}

/// No JSON the bridge answers holds a secret a call was lent.
impl<'de> Deserialize<'de> for SecretBorrow<'_> {
    fn deserialize<D: Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
        Err(D::Error::custom("a secret that is lent is never answered"))
    }
}

/// No request holds a secret the component answered: it lends one.
impl Serialize for Secret {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_none()
    }
}

/// A secret the bridge answers by its place, as a handle of its own.
impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let place = usize::deserialize(deserializer)?;
        PLACED
            .with(|placed| placed.at(place))
            .map(|held| Self::new(Held(held)))
            .ok_or_else(|| D::Error::custom("the answer names a secret that is not there"))
    }
}

/// A request of the bridge's: its JSON, and the secrets it names by their
/// place.
pub(crate) struct Request {
    pub(crate) json: Value,
    lent: Vec<Rc<secret::Secret>>,
}

impl Request {
    /// The request `value` is, with nothing where a value has none.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where a document in it is not JSON,
    /// a number is not finite, or a name is given twice.
    pub(crate) fn of(value: &impl Serialize) -> Result<Self, Failure> {
        quiet();
        // What is lent is taken before a refusal too: a secret kept in its
        // place would outlive the handle its host drops.
        let (json, lent) =
            PLACED.with(|placed| placed.within(Vec::new(), || serde_json::to_value(value)));
        // What `shapes` refuses with quotes nothing of the value.
        let json = json.map_err(|refused| Failure::new(Failure::REQUEST, refused))?;
        Ok(Self {
            json: bare(json),
            lent,
        })
    }

    /// The same, saying `value` under `name` as well.
    pub(crate) fn with(mut self, name: &str, value: impl Into<Value>) -> Self {
        if let Value::Object(fields) = &mut self.json {
            fields.insert(name.to_owned(), value.into());
        }
        self
    }

    /// Has the field `name` stand under `renamed`.
    pub(crate) fn renamed(&mut self, name: &str, renamed: &str) {
        if let Value::Object(fields) = &mut self.json
            && let Some(field) = fields.remove(name)
        {
            fields.insert(renamed.to_owned(), field);
        }
    }

    /// Has the field `name` stand in the object `owner`, under `renamed`.
    pub(crate) fn within(&mut self, owner: &str, name: &str, renamed: &str) {
        let Value::Object(fields) = &mut self.json else {
            return;
        };
        let field = fields.remove(name);
        if let (Some(field), Some(Value::Object(owner))) = (field, fields.get_mut(owner)) {
            owner.insert(renamed.to_owned(), field);
        }
    }

    /// Its JSON, as the bridge reads it.
    pub(crate) fn text(&self) -> String {
        self.json.to_string()
    }

    /// The secrets it names, lent to the call.
    pub(crate) fn secrets(&self) -> Vec<&secret::Secret> {
        self.lent.iter().map(Rc::as_ref).collect()
    }
}

/// `value` without the fields that hold nothing: the bridge takes a field
/// left out for its default, wherever it is.
fn bare(value: Value) -> Value {
    match value {
        Value::Object(fields) => fields
            .into_iter()
            .filter(|(_, field)| !field.is_null())
            .map(|(name, field)| (name, bare(field)))
            .collect(),
        Value::Array(items) => items.into_iter().map(bare).collect(),
        other => other,
    }
}

/// What the bridge answered as the JSON `text`, read as a type of the world.
///
/// # Errors
///
/// A [`Failure`] of kind `unanswered` where it is of another shape, which is
/// a fault of this crate's and quotes nothing of the answer.
pub(crate) fn answered<T: DeserializeOwned>(text: &str) -> Result<T, Failure> {
    // An answer holds a value as deep as the engine reads one, which is
    // bounded there.
    let mut reader = serde_json::Deserializer::from_str(text);
    reader.disable_recursion_limit();
    T::deserialize(&mut reader).map_err(|_| unread())
}

/// The same, where the answer names `secrets` by their place.
///
/// # Errors
///
/// As [`answered`].
pub(crate) fn answered_with<T: DeserializeOwned>(
    text: &str,
    secrets: &[secret::Secret],
) -> Result<T, Failure> {
    let beside = secrets.iter().cloned().map(Rc::new).collect();
    PLACED.with(|placed| placed.within(beside, || answered(text)).0)
}

/// The fields of an object the bridge answered, each read as a type of the
/// world on its own, and the secrets it names by their place.
pub(crate) struct Answer(Map<String, Value>, Vec<secret::Secret>);

impl Answer {
    /// The fields of the object `text` writes.
    ///
    /// # Errors
    ///
    /// As [`answered`].
    pub(crate) fn of(text: &str) -> Result<Self, Failure> {
        answered(text).map(|fields| Self(fields, Vec::new()))
    }

    /// The fields of the object `answer` writes, and the secrets beside it.
    ///
    /// # Errors
    ///
    /// As [`answered`].
    pub(crate) fn holding(answer: secret::Answer) -> Result<Self, Failure> {
        let (json, secrets) = answer.into_parts();
        answered(&json).map(|fields| Self(fields, secrets))
    }

    /// The field `name`, or nothing where it is not there, as `T`.
    ///
    /// # Errors
    ///
    /// As [`answered`].
    pub(crate) fn field<T: DeserializeOwned>(&mut self, name: &str) -> Result<T, Failure> {
        let field = self.0.remove(name).unwrap_or_default();
        serde_json::from_value(field).map_err(|_| unread())
    }

    /// The secret the field `name` names by its place, `{ "secret": n }`,
    /// as a handle.
    ///
    /// # Errors
    ///
    /// As [`answered`], where it names none that is there.
    pub(crate) fn secret(&mut self, name: &str) -> Result<Secret, Failure> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Placed {
            secret: usize,
        }
        let Placed { secret } = self.field(name)?;
        let placed = self.1.get(secret).cloned().ok_or_else(unread)?;
        Ok(handle(placed))
    }
}

/// The secret the bridge answered, as a handle.
pub(crate) fn handle(secret: secret::Secret) -> Secret {
    Secret::new(Held(Rc::new(secret)))
}

/// That an answer is of a shape the world has no type for.
pub(crate) fn unread() -> Failure {
    Failure::new(
        Failure::UNANSWERED,
        "the engine answered what the world has no type for",
    )
}

/// The kind `failure` is of, as a variant of the world: the case that holds
/// what it is `about` where there is one, the case of its name alone, and
/// `other` where the world has neither.
pub(crate) fn kind<K: DeserializeOwned>(
    failure: &Failure,
    about: Option<Value>,
    other: fn(String) -> K,
) -> K {
    about
        .and_then(|about| serde_json::from_value(json!({ failure.kind: about })).ok())
        .or_else(|| serde_json::from_value(failure.kind.into()).ok())
        .unwrap_or_else(|| other(failure.kind.to_owned()))
}

/// What `failure` says beside its message, where it says anything.
pub(crate) fn detailed(failure: &Failure) -> Option<Value> {
    (!failure.detail.is_empty()).then(|| failure.detail.clone().into())
}

/// The same where every case the failure may be of holds what it is about,
/// which holds nothing where the failure says nothing.
pub(crate) fn whole(failure: &Failure) -> Option<Value> {
    Some(failure.detail.clone().into())
}

/// What a failure of a token or a delivery names: what it is about, or which
/// of its times is not accepted.
pub(crate) fn about(failure: &Failure) -> Option<Value> {
    let named = |name| failure.detail.get(name);
    named("what").or_else(|| named("timing")).cloned()
}

/// The fields of a failure of the world's that `failure` is: its kind, a
/// case that holds what `about` says of it or `other`, its message, and what
/// its engine's error said.
pub(crate) fn fields<K: DeserializeOwned>(
    failure: Failure,
    about: fn(&Failure) -> Option<Value>,
    other: fn(String) -> K,
) -> (K, String, Option<Said>) {
    let kind = kind(&failure, about(&failure), other);
    let said = crate::said::of(&failure);
    (kind, failure.message, said)
}

/// Has a failure of the bridge's be a `$failure` of the world's, a record the
/// binding declares anew for each interface: its [`fields`], the kind a case
/// of `$refusal` that holds what `$about` says of the failure, or what else
/// it says, or nothing, where `$about` is left out.
macro_rules! refused {
    ($failure:ident, $refusal:ident) => {
        refused!($failure, $refusal, $crate::crossing::detailed);
    };
    ($failure:ident, $refusal:ident, $about:path) => {
        impl From<lunarlight_bridge::Failure> for $failure {
            fn from(failure: lunarlight_bridge::Failure) -> Self {
                let (kind, message, said) =
                    $crate::crossing::fields(failure, $about, $refusal::Other);
                Self {
                    kind,
                    message,
                    said,
                }
            }
        }
    };
}

/// The number at `name` of what `failure` says, where it says one.
pub(crate) fn number(failure: &Failure, name: &str) -> Option<u32> {
    let number = failure.detail.get(name)?.as_u64()?;
    u32::try_from(number).ok()
}

/// The text at `name` of what `failure` says, where it says one.
pub(crate) fn text(failure: &Failure, name: &str) -> Option<String> {
    Some(failure.detail.get(name)?.as_str()?.to_owned())
}

/// `items`, texts or pairs of them, as the JSON list the bridge reads.
pub(crate) fn listed(items: &impl Serialize) -> String {
    json!(items).to_string()
}

/// What a port of the host's answered, as the bridge's question loop reads
/// it.
pub(crate) fn ported(answer: Result<impl Serialize, String>) -> String {
    match answer {
        Ok(answer) => json!({ "ok": answer }),
        Err(kind) => json!({ "error": kind }),
    }
    .to_string()
}

/// `count` as the world counts, or the most it counts to: a component's
/// memory holds no more of anything.
pub(crate) fn counted(count: usize) -> u32 {
    count.try_into().unwrap_or(u32::MAX)
}

/// `count` of the world as a length, which holds it on every machine a
/// component runs on.
pub(crate) fn length(count: u32) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}
