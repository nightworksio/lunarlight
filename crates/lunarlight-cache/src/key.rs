//! What is kept, and for whom: a kind of value, declared once, and the keys
//! made from it.

use std::fmt;
use std::marker::PhantomData;

use lunarlight_crypto::{Framing, Parts};
use lunarlight_said::Message;
use lunarlight_secret::REDACTED;
use lunarlight_store::Kv;

use crate::lifetimes::Lifetimes;
use crate::messages;

/// The most bytes a key's kind, subject and name hold together: enough for
/// a name a program makes. A name often comes from a request, so without a
/// bound whoever sends the request chooses how long a key is.
///
/// A key of as many is kept in every store: where the store does not write
/// one so long, as it says by [`Kv::keeps`], it is kept under a digest of
/// it.
pub const MOST_KEY_BYTES: usize = 384;

/// What the digest of a key too long for its store is taken under.
const DIGESTED: &str = "lunarlight-cache.key.v1";

/// That a kind of value is the same for everyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Everyone {}

/// Whom a value is for: the id of a person, an account or a tenant, as the
/// application tells them apart.
///
/// It is not shown by `Debug`, as an id may be an address.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Subject(String);

impl Subject {
    /// The subject `id` names.
    ///
    /// # Errors
    ///
    /// [`KeyError::NoSubject`] where `id` is empty: it is what a reader nobody
    /// signed in as is often read as, and every such reader would share one
    /// value.
    pub fn new(id: impl Into<String>) -> Result<Self, KeyError> {
        let id = id.into();
        if id.is_empty() {
            return Err(KeyError::NoSubject);
        }
        Ok(Self(id))
    }
}

impl fmt::Debug for Subject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Subject({REDACTED})")
    }
}

/// One kind of value that is kept: its name, how long it is good for, its
/// type `V`, and whom it is for, `A`: [`Everyone`], or one [`Subject`].
///
/// It is declared once, as a constant, and every key of it is made from it,
/// so no place that reads a value leaves out whom it is for or reads it as
/// another type. Two kinds of one name share their keys, so each has a name
/// of its own.
pub struct Kind<A, V> {
    name: &'static str,
    lifetimes: Lifetimes,
    of: PhantomData<fn() -> (A, V)>,
}

impl<A, V> Kind<A, V> {
    /// The kind `name`, each value of which is kept for `lifetimes`.
    #[must_use]
    pub const fn new(name: &'static str, lifetimes: Lifetimes) -> Self {
        Self {
            name,
            lifetimes,
            of: PhantomData,
        }
    }

    /// The key `name` of this kind for `subject`, where it is for one.
    fn keyed(&self, subject: Option<&Subject>, name: &str) -> Result<Key<V>, KeyError> {
        let subject = subject.map(|subject| subject.0.clone());
        let length = self
            .name
            .len()
            .saturating_add(subject.as_deref().map_or(0, str::len))
            .saturating_add(name.len());
        if length > MOST_KEY_BYTES {
            return Err(KeyError::TooLong);
        }
        Ok(Key {
            kind: self.name,
            subject,
            name: name.to_owned(),
            lifetimes: self.lifetimes,
            of: PhantomData,
        })
    }
}

impl<V> Kind<Everyone, V> {
    /// The key `name` of this kind, whose value is served to everyone.
    ///
    /// # Errors
    ///
    /// [`KeyError::TooLong`] where the kind and `name` are longer than
    /// [`MOST_KEY_BYTES`].
    pub fn key(&self, name: &str) -> Result<Key<V>, KeyError> {
        self.keyed(None, name)
    }
}

impl<V> Kind<Subject, V> {
    /// The key `name` of this kind for `subject`, whose value is served to
    /// nobody else.
    ///
    /// # Errors
    ///
    /// [`KeyError::TooLong`] where the kind, `subject` and `name` are longer
    /// than [`MOST_KEY_BYTES`].
    pub fn key(&self, subject: &Subject, name: &str) -> Result<Key<V>, KeyError> {
        self.keyed(Some(subject), name)
    }
}

// Derived, each of these would ask as much of `A` and `V`, which are never
// held.
impl<A, V> Clone for Kind<A, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A, V> Copy for Kind<A, V> {}

impl<A, V> fmt::Debug for Kind<A, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Kind")
            .field("name", &self.name)
            .field("lifetimes", &self.lifetimes)
            .finish()
    }
}

/// Where one value of the type `V` is kept, and for how long: made by the
/// [`Kind`] it is of.
///
/// `Debug` shows the kind and neither the subject nor the name.
pub struct Key<V> {
    kind: &'static str,
    subject: Option<String>,
    name: String,
    lifetimes: Lifetimes,
    of: PhantomData<fn() -> V>,
}

impl<V> Key<V> {
    /// How long its value is kept.
    pub(crate) const fn lifetimes(&self) -> Lifetimes {
        self.lifetimes
    }

    /// The parts of the store's key for it, after `prefix` and `part`, the
    /// part of the cache it is in. Whether it is for everyone is a part of
    /// its own, so no subject and no name makes a key of one the other's.
    pub(crate) fn parts(&self, prefix: &[String], part: &str) -> Vec<String> {
        let mut parts = prefix.to_vec();
        parts.push(part.to_owned());
        match &self.subject {
            None => parts.push("everyone".to_owned()),
            Some(subject) => {
                parts.push("one".to_owned());
                parts.push(subject.clone());
            }
        }
        parts.push(self.kind.to_owned());
        parts.push(self.name.clone());
        parts
    }

    /// The key of `kv` for it, after `prefix` and `part`: its
    /// [`parts`](Self::parts), or where `kv` does not write a key so long, a
    /// digest of what follows `part`, under a word no other key has there. So a
    /// store that keeps shorter keys keeps the values of long ones too.
    pub(crate) fn within<K: Kv>(&self, kv: &K, prefix: &[String], part: &str) -> Vec<String> {
        let mut at = self.parts(prefix, part);
        if kv.keeps(&at).is_ok() {
            return at;
        }
        let own = at.split_off(prefix.len().saturating_add(1));
        let mut digest = Parts::new(Framing::BigEndian, DIGESTED);
        for part in own {
            digest.push(part);
        }
        at.extend(["long".to_owned(), digest.digest().hex()]);
        at
    }
}

impl<V> Clone for Key<V> {
    fn clone(&self) -> Self {
        Self {
            kind: self.kind,
            subject: self.subject.clone(),
            name: self.name.clone(),
            lifetimes: self.lifetimes,
            of: PhantomData,
        }
    }
}

impl<V> fmt::Debug for Key<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Key")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// Why there is no such key. It quotes nothing of what it was made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum KeyError {
    /// The subject is empty.
    NoSubject,
    /// The kind, the subject and the name are longer than
    /// [`MOST_KEY_BYTES`].
    TooLong,
}

impl KeyError {
    /// The word for this refusal, `no_subject` or `too_long`, the one a
    /// caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::NoSubject => "no_subject",
            Self::TooLong => "too_long",
        }
    }
}

impl KeyError {
    fn message(self) -> Message<'static> {
        match self {
            Self::NoSubject => messages::no_subject(),
            Self::TooLong => messages::too_long(MOST_KEY_BYTES),
        }
    }
}

lunarlight_said::says!(KeyError);

impl std::error::Error for KeyError {}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const FOREVER: Lifetimes = Lifetimes::new(Duration::from_hours(24));
    const SHARED: Kind<Everyone, String> = Kind::new("page", FOREVER);
    const OWN: Kind<Subject, String> = Kind::new("page", FOREVER);

    fn parts<V>(key: &Key<V>) -> Vec<String> {
        key.parts(&["cache".to_owned()], "entry")
    }

    #[test]
    fn a_key_says_whom_its_value_is_for() {
        let shared = SHARED.key("home").unwrap();
        assert_eq!(
            parts(&shared),
            ["cache", "entry", "everyone", "page", "home"]
        );
        let own = OWN.key(&Subject::new("7").unwrap(), "home").unwrap();
        assert_eq!(parts(&own), ["cache", "entry", "one", "7", "page", "home"]);
        assert_eq!(parts(&own.clone()), parts(&own));
        assert_eq!(own.lifetimes(), FOREVER);
    }

    /// A copy of `one` made by its `Clone`, as whatever holds one makes it.
    fn cloned<T: Clone>(one: &T) -> T {
        one.clone()
    }

    #[test]
    fn a_kind_made_and_cloned_as_a_program_runs_makes_the_keys_of_its_constant() {
        let made: Kind<Subject, String> = Kind::new("page", FOREVER);
        let subject = Subject::new("7").unwrap();
        for kind in [cloned(&made), made] {
            let key = kind.key(&subject, "home").unwrap();
            assert_eq!(parts(&key), parts(&OWN.key(&subject, "home").unwrap()));
            assert_eq!(key.lifetimes(), FOREVER);
        }
    }

    #[test]
    fn a_subject_is_never_empty() {
        let refused = Subject::new("").unwrap_err();
        assert_eq!(refused, KeyError::NoSubject);
        assert_eq!(refused.kind(), "no_subject");
        assert_eq!(
            refused.to_string(),
            "a value for one subject is kept under an id, not none"
        );
        assert_eq!(
            lunarlight_said::Says::said(&refused).json(),
            r#"{"id":"cache.no_subject","arguments":{}}"#
        );
    }

    #[test]
    fn a_key_is_taken_at_its_bound_and_refused_past_it() {
        // "page" is 4 bytes, and the subject 1.
        let name = "n".repeat(MOST_KEY_BYTES - 4);
        assert!(SHARED.key(&name).is_ok());
        let one = Subject::new("7").unwrap();
        let refused = OWN.key(&one, &name).unwrap_err();
        assert_eq!(refused, KeyError::TooLong);
        assert_eq!(refused.kind(), "too_long");
        assert_eq!(
            refused.to_string(),
            "a kind, a subject and a name are no more than 384 bytes together"
        );
        assert_eq!(
            lunarlight_said::Says::said(&refused).json(),
            r#"{"id":"cache.too_long","arguments":{"most":384}}"#
        );
        assert!(OWN.key(&one, &name[1..]).is_ok());
        assert_eq!(
            SHARED.key(&format!("{name}n")).unwrap_err(),
            KeyError::TooLong
        );
    }

    #[test]
    fn nothing_shown_names_a_subject_or_a_name() {
        let subject = Subject::new("ada@example.com").unwrap();
        let key = OWN.key(&subject, "summary").unwrap();
        let kind = OWN;
        let shown = format!("{subject:?} {key:?} {kind:?}");
        assert!(!shown.contains("ada"), "{shown}");
        assert!(!shown.contains("summary"), "{shown}");
        assert!(shown.starts_with("Subject([REDACTED]) "), "{shown}");
        assert!(shown.contains(r#"Key { kind: "page", .. }"#), "{shown}");
        assert!(shown.contains(r#"Kind { name: "page""#), "{shown}");
    }
}
