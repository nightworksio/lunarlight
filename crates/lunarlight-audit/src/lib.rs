//! Layer 3, edges: who did what to what, and when, an audit log kept in a
//! key-value store every instance of a program writes to as one log.
//!
//! An entry is written once and never changed, under a key of its own: the
//! log's prefix, the instant it was written and a random suffix, so that two
//! instances writing at the same instant each keep theirs, and a write that
//! finds its key taken writes nothing over it.
//!
//! The instant is twenty decimal digits of nanoseconds since the Unix
//! epoch, which sort as the instants do, so the log reads back in the order
//! it was written by sorting its keys.
//!
//! Each field is bounded, and an entry that holds one past its bound, an
//! empty actor or action, or a character that would not read as it is, is
//! refused rather than cut: an audit log that keeps part of what happened
//! says something else happened.
//!
//! An actor and a target name people and things, and may be a credential,
//! such as a token a client was named by, so each is held as a [`Secret`],
//! which prints as redacted, and is read with [`Secret::expose`].
//!
//! The log names no request and no application: a program that is no web
//! application keeps one as well, over the same store.
//!
//! With the `problem` feature, which is off by default, an [`AuditError`]
//! explains itself as a `lunarlight_problem::Problem`, which Moth's core
//! answers as a problem document.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;

use std::error::Error;
use std::fmt;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use lunarlight_clock::Clock;
use lunarlight_json::{Options, Value, parse_unique, quote_into};
use lunarlight_rand::{Random, RandomError};
use lunarlight_said::{Message, joined};
use lunarlight_secret::Secret;
use lunarlight_shown::{Shown, is_invisible};
use lunarlight_store::{DynKv, Kv, StoreError};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why an
/// entry was not written, or the log not read, into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

/// The most bytes of an entry's actor, in UTF-8: a user's id, an email
/// address or a client's name, and never a document.
pub const MOST_ACTOR: usize = 256;

/// The most bytes of an entry's action, in UTF-8: a word of the
/// application's, such as `note.delete`, which an operator searches by.
pub const MOST_ACTION: usize = 64;

/// The most bytes of an entry's target, in UTF-8: what was acted on, named
/// by its kind and its id or by its path.
pub const MOST_TARGET: usize = 512;

/// How many random bytes an entry's key ends in: 64 bits, written as 16
/// hexadecimal digits, so that two entries of one instant do not meet.
const SUFFIX: usize = 8;

/// How many digits an entry's instant is written in: as many as the most
/// nanoseconds a `u64` counts, so that every instant is as wide as every
/// other and their keys sort as they do.
const DIGITS: usize = 20;

/// A field of an entry, as a refusal names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Field {
    /// Who did it.
    Actor,
    /// What they did.
    Action,
    /// What they did it to.
    Target,
}

impl Field {
    /// Its name, as an entry's bytes and a refusal write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Actor => "actor",
            Self::Action => "action",
            Self::Target => "target",
        }
    }

    /// The most bytes it holds.
    #[must_use]
    pub const fn most(self) -> usize {
        match self {
            Self::Actor => MOST_ACTOR,
            Self::Action => MOST_ACTION,
            Self::Target => MOST_TARGET,
        }
    }
}

impl fmt::Display for Field {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Why an entry was not written, or the log was not read.
#[derive(Debug)]
#[non_exhaustive]
pub enum AuditError {
    /// The actor or the action is empty: an entry says who did what.
    Empty {
        /// The field.
        field: Field,
    },
    /// A field holds more bytes than it may.
    TooLong {
        /// The field.
        field: Field,
        /// The most bytes it holds.
        most: usize,
    },
    /// A field holds a control character, a line or paragraph separator, or
    /// a character that shows as nothing, such as a bidi override, which
    /// would let it pass for more than one line, for none, or for text in
    /// another order, where an operator reads the log.
    Control {
        /// The field.
        field: Field,
    },
    /// The host's clock reads an instant before the Unix epoch, or past the
    /// last a key's twenty digits hold, in 2554.
    Clock,
    /// The host gave no random bytes for the entry's key.
    Undrawn {
        /// What the host said.
        fault: RandomError,
    },
    /// The store did not answer, or refused what it was asked.
    Store {
        /// What it said.
        fault: StoreError,
    },
    /// The entry's key holds an entry already, which is kept as it is: a
    /// clock that answered one instant twice, and a source of random bytes
    /// that answered the same bytes.
    Taken,
    /// What the log's prefix holds at `entry` is no entry the log writes.
    Unreadable {
        /// The parts of its key below the log's prefix, joined by `/`.
        entry: String,
    },
}

impl AuditError {
    /// The error's kind, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Empty { .. } => "empty",
            Self::TooLong { .. } => "too_long",
            Self::Control { .. } => "control",
            Self::Clock => "clock",
            Self::Undrawn { .. } => "undrawn",
            Self::Store { .. } => "store",
            Self::Taken => "taken",
            Self::Unreadable { .. } => "unreadable",
        }
    }

    /// The field it is about, where it is about one.
    #[must_use]
    pub const fn field(&self) -> Option<Field> {
        match self {
            Self::Empty { field } | Self::TooLong { field, .. } | Self::Control { field } => {
                Some(*field)
            }
            _ => None,
        }
    }
}

impl AuditError {
    /// Names the field and its bound, and never what it held. What another
    /// program left under the log's prefix is shown with nothing hidden in
    /// it, and what the host or the store said is withheld from what leaves
    /// the program in another language.
    fn message(&self) -> Message<'static> {
        match self {
            Self::Empty { field } => messages::field_empty(field.name()),
            Self::TooLong { field, most } => messages::field_too_long(field.name(), *most),
            Self::Control { field } => messages::field_control(field.name()),
            Self::Clock => messages::clock(),
            Self::Undrawn { fault } => {
                joined::because_withheld(&messages::undrawn(), fault).into_owned()
            }
            Self::Store { fault } => {
                joined::because_withheld(&messages::store(), fault).into_owned()
            }
            Self::Taken => messages::taken(),
            Self::Unreadable { entry } => {
                messages::unreadable(&Shown(entry).to_string()).into_owned()
            }
        }
    }
}

lunarlight_said::says!(AuditError);

impl Error for AuditError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Undrawn { fault } => Some(fault),
            Self::Store { fault } => Some(fault),
            _ => None,
        }
    }
}

impl From<StoreError> for AuditError {
    fn from(fault: StoreError) -> Self {
        Self::Store { fault }
    }
}

/// An entry of the log: who did what to what, and when.
///
/// Its actor and its target may name a credential, so each is a
/// [`Secret`], and its `Debug` shows neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    actor: Secret<String>,
    action: String,
    target: Secret<String>,
    at: SystemTime,
}

impl Entry {
    /// Who did it.
    #[must_use]
    pub const fn actor(&self) -> &Secret<String> {
        &self.actor
    }

    /// What they did.
    #[must_use]
    pub fn action(&self) -> &str {
        &self.action
    }

    /// What they did it to; empty where the action is done to nothing.
    #[must_use]
    pub const fn target(&self) -> &Secret<String> {
        &self.target
    }

    /// When, as the host's clock read it.
    #[must_use]
    pub const fn at(&self) -> SystemTime {
        self.at
    }
}

/// What [`Audit::forget_before`] did: how many entries it deleted, and how
/// many keys under the log's prefix it passed over as none the log writes.
///
/// A key the log does not write stops no retention, so a log that must
/// forget after a period does, and the count says that something else
/// writes under its prefix, for an operator to look into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Forgotten {
    forgotten: usize,
    unreadable: usize,
}

impl Forgotten {
    /// How many entries were deleted.
    #[must_use]
    pub const fn forgotten(self) -> usize {
        self.forgotten
    }

    /// How many keys under the log's prefix are none the log writes, and
    /// were left as they are.
    #[must_use]
    pub const fn unreadable(self) -> usize {
        self.unreadable
    }
}

/// The application's audit log, kept in a store under one prefix.
///
/// It is made with [`Audit::new`] where the application's context is, and
/// held in the context, so a handler that acts writes its entry with
/// [`Audit::record`]. Cloning it is cheap, and each clone writes to the one
/// log.
///
/// ```
/// use lunarlight_audit::Audit;
/// use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered};
///
/// let clock = StoppedClock::at("2026-12-16T09:00:00Z".parse()?);
/// let audit = Audit::new("audit", FakeKv::default(), clock, FakeRandom::seeded(7));
/// answered(audit.record("user:7", "note.delete", "note:12"))??;
///
/// let entries = answered(audit.entries())??;
/// assert_eq!(entries[0].action(), "note.delete");
/// assert_eq!(entries[0].actor().expose(), "user:7");
/// assert!(!format!("{:?}", entries[0]).contains("user:7"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct Audit {
    prefix: String,
    kv: Arc<dyn DynKv + Send>,
    clock: Arc<dyn Clock + Send>,
    random: Arc<dyn Random + Send>,
}

/// Its prefix alone: the store and the clock are the application's.
impl fmt::Debug for Audit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Audit")
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

impl Audit {
    /// The log kept in `kv` under the key part `prefix`, each entry at the
    /// instant `clock` reads, its key ending in bytes drawn from `random`:
    /// each the host's.
    #[must_use]
    pub fn new(
        prefix: impl Into<String>,
        kv: impl Kv + Send + 'static,
        clock: impl Clock + Send + 'static,
        random: impl Random + Send + 'static,
    ) -> Self {
        Self {
            prefix: prefix.into(),
            kv: Arc::new(kv),
            clock: Arc::new(clock),
            random: Arc::new(random),
        }
    }

    /// Writes that `actor` did `action` to `target`, now, and answers the
    /// entry as it was kept. A target may be empty, where the action is
    /// done to nothing but the actor, as a sign-in is.
    ///
    /// The entry is written with a check that its key is free, so it never
    /// writes over one that is kept.
    ///
    /// # Errors
    ///
    /// [`AuditError`]: a field that is empty, too long or holds a control
    /// character, a clock or a source of random bytes that did not answer,
    /// a store that did not, and a key that holds an entry already. Where
    /// the store could not be reached, the entry may be kept all the same,
    /// as the store's `set_if` says.
    pub fn record(
        &self,
        actor: &str,
        action: &str,
        target: &str,
    ) -> impl Future<Output = Result<Entry, AuditError>> + Send + '_ {
        let made = self.made(actor, action, target);
        async move {
            let (key, entry) = made?;
            let bytes = written(&entry);
            match self.kv.set_if(&key, bytes, None).await? {
                Some(_) => Ok(entry),
                None => Err(AuditError::Taken),
            }
        }
    }

    /// Every entry of the log, in the order they were written: by their
    /// instants, and those of one instant by their keys' random suffixes.
    ///
    /// The whole log is read into memory, as the store's `list` reads a
    /// prefix, so an application that keeps it long reads a stretch of it
    /// with [`Audit::between`], and forgets what it need not keep with
    /// [`Audit::forget_before`].
    ///
    /// # Errors
    ///
    /// [`AuditError::Store`] where the store did not answer, and
    /// [`AuditError::Unreadable`] where the prefix holds a value that is no
    /// entry the log writes, or one under a key it does not write: the log
    /// is read whole or not at all, as one that leaves out what it cannot
    /// read says less than happened.
    pub async fn entries(&self) -> Result<Vec<Entry>, AuditError> {
        let mut pairs = self.kv.list(std::slice::from_ref(&self.prefix)).await?;
        pairs.sort_by(|one, other| one.key.cmp(&other.key));
        pairs
            .iter()
            .map(|pair| read(&pair.key, &pair.value))
            .collect()
    }

    /// The entries written at `from` or after it and before `to`, in the
    /// order they were written, as [`Audit::entries`] orders them.
    ///
    /// The keys under the log's prefix are listed, and the value of each
    /// whose instant is in the stretch alone is read, as an entry's key
    /// starts with its instant: a stretch of a long log costs its keys and
    /// its own entries, and not every entry's bytes.
    ///
    /// # Errors
    ///
    /// As [`Audit::entries`]: [`AuditError::Store`] where the store did not
    /// answer, and [`AuditError::Unreadable`] where the prefix holds a key
    /// the log does not write, whose instant nobody can tell, or a value in
    /// the stretch that is no entry it writes.
    pub fn between(
        &self,
        from: SystemTime,
        to: SystemTime,
    ) -> impl Future<Output = Result<Vec<Entry>, AuditError>> + Send + '_ {
        let (from, to) = (nanos(from), nanos(to));
        async move {
            let mut keys = self.kv.keys(std::slice::from_ref(&self.prefix)).await?;
            keys.sort();
            let mut entries = Vec::new();
            for key in keys {
                let (at, _) = parts(&key).ok_or_else(|| unreadable(&key))?;
                if at < from || at >= to {
                    continue;
                }
                // One another instance forgot since the keys were listed is
                // no longer in the log.
                if let Some(stamped) = self.kv.get(&key).await? {
                    entries.push(read(&key, &stamped.value)?);
                }
            }
            Ok(entries)
        }
    }

    /// Deletes every entry written before `before`, and answers how many it
    /// deleted and how many keys it passed over: what an application runs
    /// from a job of its own, so that the log keeps what its rules say to
    /// keep.
    ///
    /// A key under the log's prefix that the log does not write is left as
    /// it is and counted, and the rest are forgotten all the same: one stray
    /// key does not stop retention.
    ///
    /// # Errors
    ///
    /// [`AuditError::Store`] where the store did not answer; what was
    /// deleted before it stays deleted.
    pub fn forget_before(
        &self,
        before: SystemTime,
    ) -> impl Future<Output = Result<Forgotten, AuditError>> + Send + '_ {
        let before = nanos(before);
        async move {
            let keys = self.kv.keys(std::slice::from_ref(&self.prefix)).await?;
            let mut done = Forgotten::default();
            for key in keys {
                let Some((at, _)) = parts(&key) else {
                    done.unreadable = done.unreadable.saturating_add(1);
                    continue;
                };
                if at >= before {
                    continue;
                }
                // An entry is never changed, so the one read is the one
                // deleted, unless another instance deleted it first.
                if let Some(stamped) = self.kv.get(&key).await?
                    && self.kv.delete_if(&key, stamped.versionstamp).await?
                {
                    done.forgotten = done.forgotten.saturating_add(1);
                }
            }
            Ok(done)
        }
    }

    /// The key and the entry of `actor`'s `action` to `target`, now.
    fn made(
        &self,
        actor: &str,
        action: &str,
        target: &str,
    ) -> Result<(Vec<String>, Entry), AuditError> {
        fit(Field::Actor, actor)?;
        fit(Field::Action, action)?;
        fit(Field::Target, target)?;
        let at = u64::try_from(self.clock.now().as_nanosecond()).map_err(|_| AuditError::Clock)?;
        let mut drawn = [0_u8; SUFFIX];
        self.random
            .fill(&mut drawn)
            .map_err(|fault| AuditError::Undrawn { fault })?;
        let key = vec![
            self.prefix.clone(),
            instant(at),
            lunarlight_encoding::encode_hex(&drawn),
        ];
        let entry = Entry {
            actor: Secret::named("actor", actor),
            action: action.to_owned(),
            target: Secret::named("target", target),
            at: time(at).ok_or(AuditError::Clock)?,
        };
        Ok((key, entry))
    }
}

/// Whether `text` is one `field` keeps: not empty where it is the actor or
/// the action, within its bound, and of no control character and none
/// [`is_invisible`] names: one that shows as nothing or ends a line without
/// being a line feed, which is `lunarlight-shown`'s list, so the log
/// refuses what a terminal would show as an escape.
fn fit(field: Field, text: &str) -> Result<(), AuditError> {
    if text.is_empty() && field != Field::Target {
        return Err(AuditError::Empty { field });
    }
    if text.len() > field.most() {
        return Err(AuditError::TooLong {
            field,
            most: field.most(),
        });
    }
    if text
        .chars()
        .any(|character| character.is_control() || is_invisible(character))
    {
        return Err(AuditError::Control { field });
    }
    Ok(())
}

/// The nanoseconds since the Unix epoch of `at`: an instant before the
/// epoch is before every entry, and one past the last a key holds is past
/// each.
fn nanos(at: SystemTime) -> u64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_nanos()).unwrap_or(u64::MAX)
        })
}

/// `at` nanoseconds since the Unix epoch, in [`DIGITS`] digits.
fn instant(at: u64) -> String {
    format!("{at:0DIGITS$}")
}

/// The instant and the suffix of an entry's `key`, where it is a key the
/// log writes: its prefix, an instant and a suffix, each as wide as the
/// log writes it.
fn parts(key: &[String]) -> Option<(u64, &str)> {
    let [_, at, suffix] = key else {
        return None;
    };
    let digits = at.len() == DIGITS && at.bytes().all(|byte| byte.is_ascii_digit());
    let drawn = suffix.len() == SUFFIX.saturating_mul(2)
        && suffix
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    if !(digits && drawn) {
        return None;
    }
    Some((at.parse().ok()?, suffix))
}

/// The bytes `entry` is kept as: a JSON object of its actor, its action,
/// its target and its instant, in that order, each a string, with no space
/// between, each string quoted as `JSON.stringify` quotes it, so that every
/// language writes the same bytes.
fn written(entry: &Entry) -> Vec<u8> {
    let at = nanos(entry.at);
    let mut out = String::from("{\"actor\":");
    quote_into(&mut out, entry.actor.expose());
    out.push_str(",\"action\":");
    quote_into(&mut out, &entry.action);
    out.push_str(",\"target\":");
    quote_into(&mut out, entry.target.expose());
    out.push_str(",\"at\":\"");
    out.push_str(&instant(at));
    out.push_str("\"}");
    out.into_bytes()
}

/// The entry kept at `key` as `value`, where it is one the log wrote: its
/// fields fit, its instant is its key's, and its bytes are those it is
/// written as, so that no other writer's value passes for one.
fn read(key: &[String], value: &[u8]) -> Result<Entry, AuditError> {
    let (at, _) = parts(key).ok_or_else(|| unreadable(key))?;
    let entry = std::str::from_utf8(value)
        .ok()
        .and_then(|text| fields(text, at))
        .ok_or_else(|| unreadable(key))?;
    if written(&entry) != value {
        return Err(unreadable(key));
    }
    Ok(entry)
}

/// The entry `text` writes, of the instant `at` its key names, where it is
/// an object of the three texts and the instant, each field fit.
fn fields(text: &str, at: u64) -> Option<Entry> {
    let document = parse_unique(text, &Options::new()).ok()?;
    let Value::Object(object) = document.root().value() else {
        return None;
    };
    let field = |field: Field| -> Option<String> {
        let text = object.get(field.name())?.as_str()?;
        fit(field, text).ok()?;
        Some(text.to_owned())
    };
    if object.get("at")?.as_str()? != instant(at) {
        return None;
    }
    Some(Entry {
        actor: Secret::named("actor", field(Field::Actor)?),
        action: field(Field::Action)?,
        target: Secret::named("target", field(Field::Target)?),
        at: time(at)?,
    })
}

/// The instant `at` nanoseconds after the Unix epoch, where the host's
/// time holds it.
fn time(at: u64) -> Option<SystemTime> {
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_nanos(at))
}

/// The refusal of what the log's prefix holds at `key`, named by the parts
/// below the prefix.
fn unreadable(key: &[String]) -> AuditError {
    AuditError::Unreadable {
        entry: key.get(1..).unwrap_or_default().join("/"),
    }
}

#[cfg(test)]
mod tests;
