//! `Lunarlight\Backoff\Breaker`, a circuit breaker, with what it is asked
//! and told: an `Admission`, an `Outcome`, and the kinds of each.

use std::time::Duration;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use jiff::Timestamp;

use super::kept::{self, Members};
use super::{MOST, MOST_COUNT, Target, Trip, UNREADABLE, drawn, millis};
use crate::entries::{json_serializable, unexpected_value_exception};
use crate::thrown::{Made, made_by_factories, thrown_by_factories};
use crate::{failure, time};

/// Which way an `Admission` went, by the name it has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Backoff\\AdmissionKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionKind {
    /// Let through: the breaker is closed.
    #[php(value = "closed")]
    Closed,
    /// Let through as the one trial of a half-open breaker.
    #[php(value = "trial")]
    Trial,
    /// Refused: the breaker is open, and its pause not over.
    #[php(value = "open")]
    Open,
    /// Refused: the breaker is half-open, and another request is its
    /// trial.
    #[php(value = "trying")]
    Trying,
}

impl AdmissionKind {
    /// Every case, in the order they are declared.
    const ALL: [Self; 4] = [Self::Closed, Self::Trial, Self::Open, Self::Trying];

    /// The crate's kind this case is.
    const fn read(self) -> lunarlight_backoff::AdmissionKind {
        match self {
            Self::Closed => lunarlight_backoff::AdmissionKind::Closed,
            Self::Trial => lunarlight_backoff::AdmissionKind::Trial,
            Self::Open => lunarlight_backoff::AdmissionKind::Open,
            Self::Trying => lunarlight_backoff::AdmissionKind::Trying,
        }
    }

    /// The case the crate's kind is. The crate's kinds may grow, and one
    /// PHP has no case for yet is an `Error` that names it, which no build
    /// of the extension's own crate makes: no other case is said in its
    /// place, as that would be right for another admission. It is made
    /// before it is known to be needed, as a closure for it would be code
    /// no admission runs.
    ///
    /// # Errors
    ///
    /// That `Error`.
    fn of(kind: lunarlight_backoff::AdmissionKind) -> Result<Self, PhpException> {
        let unknown = failure::failed("the crate named a kind PHP has no case for", kind.name());
        let case = Self::ALL.into_iter().find(|case| case.read() == kind);
        case.ok_or(unknown)
    }
}

/// What a request a breaker let through came to, by the name it has in
/// every language.
#[php_enum]
#[php(name = "Lunarlight\\Backoff\\OutcomeKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeKind {
    /// The service answered, whatever it answered, short of a failure or a
    /// rate limit.
    #[php(value = "answered")]
    Answered,
    /// The service failed.
    #[php(value = "failed")]
    Failed,
    /// The service refused it for its rate limit.
    #[php(value = "throttled")]
    Throttled,
    /// The request was never sent, or was given up before it was answered.
    #[php(value = "untold")]
    Untold,
}

/// Whether a breaker lets a request go, and until when it does not, with
/// the breaker as it is after it was asked: a trial it let through holds
/// it. The admission is handed back to `Breaker::settle()` with the
/// request's outcome, which is how a late answer is told from the trial's.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Admission")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Admission {
    admission: lunarlight_backoff::Admission,
    breaker: lunarlight_backoff::Breaker,
}

/// A closed breaker's admission: what an object PHP makes with no
/// constructor holds, which PHP never makes of a final class of an
/// extension.
impl Default for Admission {
    fn default() -> Self {
        let mut breaker = lunarlight_backoff::Breaker::CLOSED;
        let trip = lunarlight_backoff::Trip::STANDARD;
        let admission = breaker.admit(&trip, Timestamp::UNIX_EPOCH);
        Self { admission, breaker }
    }
}

#[php_impl]
impl Admission {
    /// Which way it went.
    ///
    /// # Errors
    ///
    /// An `Error` where the crate names a kind PHP has no case for, which
    /// no build of the extension's own crate does.
    #[php(getter)]
    pub fn get_kind(&self) -> Result<AdmissionKind, PhpException> {
        AdmissionKind::of(self.admission.kind())
    }

    /// When a trial stops holding the breaker, where it let one through,
    /// and where it refused, when to ask again: when the pause or the
    /// trial's hold ends, in milliseconds since 1970. `null` where the
    /// breaker is closed.
    ///
    /// The crate answers it to the millisecond, so that one past the latest
    /// year a date holds is read as a store keeps it.
    #[php(getter)]
    pub fn get_until(&self) -> Option<i64> {
        self.admission.until_ms().map(super::instant)
    }

    /// Whether the request may go.
    #[php(getter)]
    pub fn get_admitted(&self) -> bool {
        self.admission.admitted()
    }

    /// The breaker after it was asked, to be kept.
    #[php(getter)]
    pub fn get_breaker(&self) -> Breaker {
        Breaker(self.breaker)
    }
}

/// What a request a breaker let through came to, as the breaker counts
/// it. Which answers are which is the caller's to say, who knows the
/// service.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Outcome")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Outcome {
    kind: OutcomeKind,
    target: Option<lunarlight_backoff::Target>,
    after: Option<Duration>,
}

/// An answer: what an object PHP makes with no constructor holds, which
/// PHP never makes of a final class of an extension.
impl Default for Outcome {
    fn default() -> Self {
        Self::answered()
    }
}

#[php_impl]
impl Outcome {
    /// The service answered, whatever it answered, short of a failure or a
    /// rate limit.
    pub fn answered() -> Self {
        Self::of(OutcomeKind::Answered)
    }

    /// The service failed, about `target` where there was one.
    pub fn failed(target: Option<&Target>) -> Self {
        Self {
            target: target.map(|target| target.0),
            ..Self::of(OutcomeKind::Failed)
        }
    }

    /// The service failed, about the target `name` stands for.
    #[php(sensitive(name))]
    pub fn failed_about(name: ext_php_rs::binary_slice::BinarySlice<u8>) -> Self {
        Self::failed(Some(&Target::of(name)))
    }

    /// The service refused it for its rate limit, naming a wait of `after`
    /// milliseconds where it did.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `after` is below 0 or above `Backoff::MOST`.
    pub fn throttled(after: Option<i64>) -> Result<Self, PhpException> {
        let after = after
            .map(|after| millis(after, "the wait a rate limit names"))
            .transpose()?;
        Ok(Self {
            after,
            ..Self::of(OutcomeKind::Throttled)
        })
    }

    /// The request was never sent, or was given up before it was answered:
    /// it says nothing of the service.
    pub fn untold() -> Self {
        Self::of(OutcomeKind::Untold)
    }

    /// Which outcome it is.
    #[php(getter)]
    pub fn get_kind(&self) -> OutcomeKind {
        self.kind
    }

    /// What a failure was about, where it was about anything.
    #[php(getter)]
    pub fn get_target(&self) -> Option<Target> {
        self.target.map(Target)
    }

    /// How long a rate limit asked to wait, in milliseconds, where it named
    /// a wait.
    #[php(getter)]
    pub fn get_after(&self) -> Option<i64> {
        self.after.map(super::ms)
    }
}

impl Outcome {
    /// An outcome of `kind` about nothing, naming no wait.
    const fn of(kind: OutcomeKind) -> Self {
        Self {
            kind,
            target: None,
            after: None,
        }
    }

    /// The crate's outcome this is.
    const fn read(&self) -> lunarlight_backoff::Outcome {
        match self.kind {
            OutcomeKind::Answered => lunarlight_backoff::Outcome::Answered,
            OutcomeKind::Failed => lunarlight_backoff::Outcome::Failed(self.target),
            OutcomeKind::Throttled => lunarlight_backoff::Outcome::Throttled(self.after),
            OutcomeKind::Untold => lunarlight_backoff::Outcome::Untold,
        }
    }
}

/// The members of a kept breaker: two counts, two instants that may be
/// `null`, and a target's hash that may be.
const KEPT: Members = Members(&[
    ("failures", MOST_COUNT, false),
    ("trips", MOST_COUNT, false),
    ("open_until_ms", MOST, true),
    ("trial_until_ms", MOST, true),
    ("target", MOST_COUNT, true),
]);

/// Whether to ask a service that has been failing, and what its answers
/// say of it: a circuit breaker.
///
/// After `Trip::$failures` failures in a row it opens, and refuses every
/// request for a pause, without asking. Once the pause is over it is
/// half-open: it lets one request through as a trial, and refuses the rest
/// until that is answered. A trial that is answered closes it; one that
/// fails opens it for twice the pause, up to the longest.
///
/// It holds numbers and nothing else, the same JSON in every language,
/// `{ "failures", "trips", "open_until_ms", "trial_until_ms", "target" }`,
/// so a breaker one language wrote another reads. It never changes:
/// `admit()` and `settle()` answer the breaker as it is after them, and a
/// breaker shared through a store is written back only where the store
/// still holds what was read.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Breaker")]
#[php(implements(ce = json_serializable, stub = "\\JsonSerializable"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Breaker(lunarlight_backoff::Breaker);

/// A breaker that has seen nothing, closed: what `closed()` answers, and
/// what the object holds that PHP makes before it refuses `new`.
impl Default for Breaker {
    fn default() -> Self {
        Self::closed()
    }
}

#[php_impl]
impl Breaker {
    /// The latest instant a breaker holds, in milliseconds since 1970:
    /// 2^53 − 1, the most a TypeScript number holds exactly, so that every
    /// language keeps the same breaker.
    const MOST_INSTANT: i64 = MOST;
    /// The most a count of a breaker is: what 32 bits hold.
    const MOST_COUNT: i64 = MOST_COUNT;

    /// A breaker that has seen nothing: closed.
    pub fn closed() -> Self {
        Self(lunarlight_backoff::Breaker::CLOSED)
    }

    /// The breaker a store kept as `kept`: the JSON object it was written
    /// as, decoded into an array. The three members that may be `null` may
    /// also be left out.
    ///
    /// # Errors
    ///
    /// An `UnreadableBreaker` where it is no breaker.
    #[php(sensitive(kept))]
    pub fn from_array(kept: &Zval) -> Result<Self, PhpException> {
        KEPT.read("breaker", kept)
            .map(Self)
            .map_err(|why| Made::new(UnreadableBreaker::default(), why).thrown())
    }

    /// The breaker as a store keeps it, to be written as a JSON object.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn to_array(&self) -> Result<Zval, PhpException> {
        kept::written(&self.0)
    }

    /// What `json_encode` writes of it: the breaker as a store keeps it.
    ///
    /// # Errors
    ///
    /// As `toArray()`.
    pub fn json_serialize(&self) -> Result<Zval, PhpException> {
        self.to_array()
    }

    /// Whether a request may go at the time `clock`, a
    /// `Lunarlight\Clock\Clock` or a PSR-20 `ClockInterface`, tells, as
    /// `trip` says, with the breaker after it: where the request is the
    /// trial of a half-open breaker, the breaker held for it. PHP's own
    /// clock tells the time where none is given, and an instant before 1970
    /// is 1970.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `clock` is neither or its `now()` answers no
    /// date, and what its `now()` throws, as it is.
    pub fn admit(&self, trip: &Trip, clock: Option<&Zval>) -> Result<Admission, PhpException> {
        let now = time::told(clock)?;
        let mut breaker = self.0;
        let admission = breaker.admit(&trip.0, now);
        Ok(Admission { admission, breaker })
    }

    /// The breaker after the request `admission` let through came to
    /// `outcome`, at the time `clock` tells, as `trip` says. `draw` moves
    /// the pause where it opens and the trip's pause is jittered, as
    /// `Backoff::wait()` takes it. An admission that refused the request
    /// changes nothing: that request was never sent.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `draw` is not from 0 to 65,535; and what
    /// `admit()` throws of `clock`.
    pub fn settle(
        &self,
        trip: &Trip,
        admission: &Admission,
        outcome: &Outcome,
        clock: Option<&Zval>,
        draw: Option<i64>,
    ) -> Result<Self, PhpException> {
        let draw = drawn(draw)?;
        let now = time::told(clock)?;
        let mut breaker = self.0;
        breaker.settle(&trip.0, admission.admission, outcome.read(), now, draw);
        Ok(Self(breaker))
    }

    /// How many failures were counted in a row.
    #[php(getter)]
    pub fn get_failures(&self) -> i64 {
        i64::from(self.0.failures())
    }

    /// How many times it opened in a row, with no success in between.
    #[php(getter)]
    pub fn get_trips(&self) -> i64 {
        i64::from(self.0.trips())
    }

    /// When its pause ends, in milliseconds since 1970, where it opened.
    /// Past it, it is half-open.
    #[php(getter)]
    pub fn get_open_until(&self) -> Option<i64> {
        self.0.open_until_ms().map(super::instant)
    }

    /// When the trial that holds it stops holding it, in milliseconds
    /// since 1970, where one was let through.
    #[php(getter)]
    pub fn get_trial_until(&self) -> Option<i64> {
        self.0.trial_until_ms().map(super::instant)
    }

    /// What the last counted failure was about, where it was about
    /// anything.
    #[php(getter)]
    pub fn get_target(&self) -> Option<Target> {
        self.0.target().map(Target)
    }
}

/// A kept breaker that is not one: not an object of its five members, or
/// a number out of the range a breaker holds. Its kind is `unreadable` in
/// every language.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\UnreadableBreaker")]
#[php(extends(ce = unexpected_value_exception, stub = "\\UnexpectedValueException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct UnreadableBreaker {
    kind: &'static str,
}

/// What every one holds, an object PHP makes with no constructor among
/// them, which PHP never makes of a final class of an extension.
impl Default for UnreadableBreaker {
    fn default() -> Self {
        Self { kind: UNREADABLE }
    }
}

#[php_impl]
impl UnreadableBreaker {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}
