//! Values learned while the process runs, and removed from then on.
//!
//! A [`Redactor`] does not change, and a secret often becomes known only
//! after it was built: a token minted at run time, a secret read when it is
//! first needed. [`Learned`] holds them as they come, shared by every clone,
//! and hands out a redactor of the rules and every value it holds.
//!
//! How they are held is said before there are any, by a [`LearnedBuilder`],
//! and is settled from then on: a margin or a clock one clone changed would
//! change what every other clone lets go.
//!
//! A value is held until it can no longer be valid, where a clock says when
//! that is, and for as long as the process runs where none does. However
//! many there are, none is let go before its time: a value forgotten to
//! save memory is a value that is written. Past a count the caller chose,
//! that is said once instead.

use std::fmt;
use std::future::Future;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_secret::{Secret, SecretError, SecretText, Secrets};

use crate::error::RuleError;
use crate::gate::Gate;
use crate::redactor::{Builder, Redactor};
use crate::rules::breaks;
use crate::spelling::spellings;

/// Every value learned while the process runs, shared by every clone.
///
/// Its `Debug` names each value it holds and until when, and shows none.
#[derive(Clone)]
pub struct Learned(Arc<Mutex<Held>>);

/// How long a value is held: until a time, or for as long as the process
/// runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Until {
    /// Through the time.
    At(Timestamp),
    /// For as long as the process runs.
    Ever,
}

/// One value held, and the latest time it was learned to expire at, where
/// it was: a sending that says none keeps to it.
struct Entry {
    secret: Secret<String>,
    until: Until,
    expires: Option<Timestamp>,
}

/// Whether more values are held than are many, and whether that was said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Crowded {
    /// No more are held.
    Not,
    /// More are held, not yet said.
    Unsaid,
    /// More are held, and that was said once.
    Said,
}

/// How the values learned are held, before there are any: what
/// [`Learned::builder`] starts and [`LearnedBuilder::build`] ends.
///
/// Its `Debug` names the secrets its rules know, and shows none.
#[derive(Clone)]
pub struct LearnedBuilder {
    rules: Builder,
    shortest: NonZeroUsize,
    many: NonZeroUsize,
    margin: SignedDuration,
    retained: SignedDuration,
    spelled: bool,
    clock: Option<Arc<dyn Clock + Send>>,
}

impl fmt::Debug for LearnedBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LearnedBuilder")
            .field("rules", &self.rules)
            .field("shortest", &self.shortest)
            .field("many", &self.many)
            .field("margin", &self.margin)
            .field("retained", &self.retained)
            .field("spelled", &self.spelled)
            .field("timed", &self.clock.is_some())
            .finish()
    }
}

impl LearnedBuilder {
    /// The same, letting go by `clock` of a value once it can no longer be
    /// valid: [`Learned::MARGIN`] after its expiry where it has one, and
    /// [`Learned::RETAINED`] after it was last sent where it was only sent.
    #[must_use]
    pub fn timed(self, clock: impl Clock + Send + 'static) -> Self {
        Self {
            clock: Some(Arc::new(clock)),
            ..self
        }
    }

    /// The same, holding a value `margin` past its expiry.
    #[must_use]
    pub fn margin(self, margin: SignedDuration) -> Self {
        Self { margin, ..self }
    }

    /// The same, holding a value that was only sent for `retained` after it
    /// was last sent.
    #[must_use]
    pub fn retained(self, retained: SignedDuration) -> Self {
        Self { retained, ..self }
    }

    /// The same, taking `many` values for many.
    #[must_use]
    pub fn crowded_past(self, many: NonZeroUsize) -> Self {
        Self { many, ..self }
    }

    /// The same, removing each value in every
    /// [`Spelling`](crate::Spelling) as well as as it is.
    #[must_use]
    pub fn spelled(self) -> Self {
        Self {
            spelled: true,
            ..self
        }
    }

    /// How many values are many, as [`Learned::many`] says it of the values
    /// built.
    #[must_use]
    pub const fn many(&self) -> NonZeroUsize {
        self.many
    }

    /// The values, none of them learned yet, held as this says by every
    /// clone.
    #[must_use]
    pub fn build(self) -> Learned {
        Learned(Arc::new(Mutex::new(Held {
            settings: self,
            values: Vec::new(),
            next: None,
            built: None,
            crowded: Crowded::Not,
        })))
    }
}

struct Held {
    settings: LearnedBuilder,
    values: Vec<Entry>,
    /// The soonest time a value is held through.
    next: Option<Timestamp>,
    /// The redactor of the rules and the values, until they change.
    built: Option<Redactor>,
    crowded: Crowded,
}

impl fmt::Debug for Learned {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let held = self.held();
        let mut values: Vec<(String, Until)> = held
            .values
            .iter()
            .map(|value| (value.secret.redacted(), value.until))
            .collect();
        values.sort();
        f.debug_struct("Learned")
            .field("shortest", &held.settings.shortest)
            .field("many", &held.settings.many)
            .field("timed", &held.settings.clock.is_some())
            .field("values", &values)
            .finish_non_exhaustive()
    }
}

impl Held {
    fn now(&self) -> Option<Timestamp> {
        self.settings.clock.as_ref().map(Clock::now)
    }

    /// `secret` held until `until`, or longer where it is held longer, and
    /// shown by the name of the one held longest. Where it was learned to
    /// expire at `expires`, the latest such time is remembered for it.
    fn hold(&mut self, secret: &Secret<String>, until: Until, expires: Option<Timestamp>) {
        if secret.expose().trim().is_empty() {
            return;
        }
        let found = self
            .values
            .iter_mut()
            .find(|value| value.secret.expose() == secret.expose());
        match found {
            Some(value) => {
                value.expires = value.expires.max(expires);
                if value.until >= until {
                    return;
                }
                value.secret = secret.clone();
                value.until = until;
            }
            None => self.values.push(Entry {
                secret: secret.clone(),
                until,
                expires,
            }),
        }
        self.built = None;
        if let Until::At(at) = until {
            self.next = Some(self.next.map_or(at, |next| next.min(at)));
        }
        if self.values.len() > self.settings.many.get() && self.crowded == Crowded::Not {
            self.crowded = Crowded::Unsaid;
        }
    }

    /// Every value held until a time already past let go, where there is a
    /// clock: a value is held through its time.
    fn prune(&mut self) {
        let (Some(now), Some(next)) = (self.now(), self.next) else {
            return;
        };
        if next >= now {
            return;
        }
        let before = self.values.len();
        self.values
            .retain(|value| !matches!(value.until, Until::At(at) if at < now));
        if self.values.len() != before {
            self.built = None;
        }
        self.next = self
            .values
            .iter()
            .filter_map(|value| match value.until {
                Until::At(at) => Some(at),
                Until::Ever => None,
            })
            .min();
        if self.values.len() <= self.settings.many.get() {
            self.crowded = Crowded::Not;
        }
    }

    /// The latest time the value `value` was learned to expire at, where it
    /// is held and was learned so.
    fn expires(&self, value: &str) -> Option<Timestamp> {
        self.values
            .iter()
            .find(|held| held.secret.expose() == value)
            .and_then(|held| held.expires)
    }

    /// How long a value that expires at `expires` is held: the margin past
    /// it, or for as long as the process runs where there is no clock.
    fn expiring(&self, expires: Timestamp) -> Until {
        match self.now() {
            Some(_) => Self::after(expires, self.settings.margin),
            None => Until::Ever,
        }
    }

    /// The time `by` after `from`, or for as long as the process runs where
    /// that is past the last time there is.
    fn after(from: Timestamp, by: SignedDuration) -> Until {
        from.checked_add(by).map_or(Until::Ever, Until::At)
    }

    /// Each value held of at least the shortest length, in each spelling
    /// where it is to be spelled.
    fn known(&self) -> Vec<Secret<String>> {
        let shortest = self.settings.shortest.get();
        let long = self
            .values
            .iter()
            .map(|value| &value.secret)
            .filter(|secret| secret.expose().chars().count() >= shortest);
        if self.settings.spelled {
            long.flat_map(spellings).collect()
        } else {
            long.cloned().collect()
        }
    }
}

impl Learned {
    /// How long after its expiry a value is still held, for a clock that
    /// runs behind the one that set it.
    pub const MARGIN: SignedDuration = SignedDuration::from_mins(10);

    /// How long a value of no known expiry, known only by its sending, is
    /// held after it was last sent. A value whose expiry is known is held
    /// [`Learned::MARGIN`] past it instead, however it is sent.
    pub const RETAINED: SignedDuration = SignedDuration::from_hours(24);

    /// How many values are many unless the caller says otherwise: past it,
    /// every value is still held and removed, and [`Learned::crowded`] says
    /// so once.
    pub const MANY_VALUES: NonZeroUsize = match NonZeroUsize::new(4096) {
        Some(many) => many,
        None => NonZeroUsize::MIN,
    };

    /// Values to be learned for a redactor of `rules`, each left alone where
    /// it is shorter than `shortest` characters: a short value stands for
    /// every place its characters are.
    ///
    /// It lets go of no value until it is given a clock, and takes
    /// [`Learned::MANY_VALUES`] values for many.
    #[must_use]
    pub const fn builder(rules: Builder, shortest: NonZeroUsize) -> LearnedBuilder {
        LearnedBuilder {
            rules,
            shortest,
            many: Self::MANY_VALUES,
            margin: Self::MARGIN,
            retained: Self::RETAINED,
            spelled: false,
            clock: None,
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        // A panic while the lock was held leaves values that are all still
        // to be removed, so the lock is taken all the same.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `secret` held for as long as the process runs, and each line of a
    /// value that spans lines on its own as well: a key's lines are written
    /// one at a time as often as whole. A secret that carries when it
    /// expires is held as [`Learned::keep_until`] holds it, until it can no
    /// longer be valid.
    ///
    /// Every line of at least the shortest length is held, whatever it
    /// reads as. A secret that is a whole document, such as a service
    /// account's JSON, makes each of its lines a known value, among them
    /// lines such as `"type": "service_account",` that are no secret, and
    /// those are removed from every text from then on. A caller that keeps
    /// such a document keeps the values in it, the private key among them,
    /// rather than the document.
    pub fn keep(&self, secret: &Secret<String>) {
        let mut held = self.held();
        held.prune();
        let expires = secret.expires();
        let until = expires.map_or(Until::Ever, |expires| held.expiring(expires));
        for part in parts(secret) {
            held.hold(&part, until, expires);
        }
    }

    /// `secret`, which expires at `expires`, held until it can no longer be
    /// valid, and each of its lines as well. Without a clock it is held for
    /// as long as the process runs. `expires` is what is held to, whatever
    /// the secret carries.
    pub fn keep_until(&self, secret: &Secret<String>, expires: Timestamp) {
        let mut held = self.held();
        held.prune();
        let until = held.expiring(expires);
        for part in parts(secret) {
            held.hold(&part, until, Some(expires));
        }
    }

    /// Every secret `text` carries held until it can no longer be valid: a
    /// URL or a header as it was sent, which may carry a value that was
    /// minted for it. A secret whose expiry is known, because it carries
    /// it or because its value was learned with one before, is held as
    /// [`Learned::keep_until`] holds it, the margin past its expiry however
    /// often it is sent: a sending does not make a value valid for longer.
    /// Any other is held for the time retained after it was last sent.
    /// Without a clock each is held for as long as the process runs.
    pub fn sent(&self, text: &SecretText) {
        let mut held = self.held();
        held.prune();
        let retained = match held.now() {
            Some(now) => Held::after(now, held.settings.retained),
            None => Until::Ever,
        };
        for secret in text.secrets() {
            let expires = secret.expires().or_else(|| held.expires(secret.expose()));
            match expires {
                Some(expires) => {
                    let until = held.expiring(expires);
                    for part in parts(secret) {
                        held.hold(&part, until, Some(expires));
                    }
                }
                None => held.hold(secret, retained, None),
            }
        }
    }

    /// How many values are many: [`Learned::MANY_VALUES`], or what
    /// [`LearnedBuilder::crowded_past`] set. A caller that reads its own
    /// count of what it handed over warns as it nears this, before
    /// [`Learned::crowded`] says it is past.
    #[must_use]
    pub fn many(&self) -> NonZeroUsize {
        self.held().settings.many
    }

    /// How many values are held, where more are held than are many, told
    /// once each time it becomes so.
    #[must_use]
    pub fn crowded(&self) -> Option<usize> {
        let mut held = self.held();
        held.prune();
        (held.crowded == Crowded::Unsaid).then(|| {
            held.crowded = Crowded::Said;
            held.values.len()
        })
    }

    /// A redactor of the rules and every value held now, built again only
    /// where they changed since it was last asked for.
    ///
    /// # Errors
    ///
    /// [`RuleError`] where the rules are none a redactor can be made of, or
    /// the values are too many to be looked for at once. Write nothing then:
    /// what is not redacted is not written.
    pub fn redactor(&self) -> Result<Redactor, RuleError> {
        let mut held = self.held();
        held.prune();
        if let Some(built) = &held.built {
            return Ok(built.clone());
        }
        let mut rules = held.settings.rules.clone();
        rules.add_known(held.known());
        let built = rules.build()?;
        held.built = Some(built.clone());
        Ok(built)
    }

    /// A gate for every value held now of at least the shortest length.
    ///
    /// # Errors
    ///
    /// [`RuleError::Known`] where they are too many to be looked for at once.
    pub fn gate(&self) -> Result<Gate, RuleError> {
        let mut held = self.held();
        held.prune();
        Gate::new(&held.known())
    }
}

/// `secret`, and each of its lines where it has more than one, by its name.
///
/// A line ends where the rules end one, at [`breaks`]: a `\n` or a `\r`,
/// the lone `\r` of a value written with classic Mac OS line ends
/// included. A value is found in a text line by line, so a line of it that
/// a text may write alone is held alone. The empty line between the two
/// bytes of a `\r\n`, and the one after a last line end, are blank, and no
/// blank value is held.
fn parts(secret: &Secret<String>) -> Vec<Secret<String>> {
    let value = secret.expose();
    let ends = |character: char| u8::try_from(character).is_ok_and(breaks);
    let lines = value.split(ends).filter(|line| *line != value);
    std::iter::once(value.as_str())
        .chain(lines)
        .map(|part| secret.derived(part))
        .collect()
}

/// `secrets`, each secret read through them held by `learned` as
/// [`Learned::keep`] holds it: for as long as the process runs, or until it
/// can no longer be valid where it carries when it expires.
///
/// Its `Debug` shows what is learned, and nothing of the port, which may
/// hold secrets of its own.
#[derive(Clone, Copy)]
pub struct Kept<'a, S> {
    secrets: &'a S,
    learned: &'a Learned,
}

impl<S> fmt::Debug for Kept<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Kept")
            .field("learned", self.learned)
            .finish_non_exhaustive()
    }
}

impl<'a, S> Kept<'a, S> {
    /// `secrets`, each secret read held by `learned`.
    #[must_use]
    pub const fn new(secrets: &'a S, learned: &'a Learned) -> Self {
        Self { secrets, learned }
    }
}

impl<S: Secrets> Secrets for Kept<'_, S> {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        let read = self.secrets.get(name);
        let learned = self.learned;
        async move {
            let secret = read.await?;
            learned.keep(&secret);
            Ok(secret)
        }
    }
}

#[cfg(test)]
mod tests;
