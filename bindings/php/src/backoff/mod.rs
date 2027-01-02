//! `Lunarlight\Backoff\…`: how long to wait before trying again, how a wait
//! is spread at random, when to stop asking a service that keeps failing,
//! and how fast requests may come, over the crate.
//!
//! Every wait and every instant is a whole number of milliseconds, the
//! instants since 1970, as the crate's vectors write them in every
//! language, and each is held to 2^53 − 1, the most a TypeScript number
//! holds exactly. A breaker and a bucket are told the time by a clock, the
//! extension's own or one of PSR-20, and by PHP's own where none is given,
//! and each is a value: a call answers the breaker or the bucket after it,
//! which the caller keeps.

mod breaker;
mod bucket;
mod kept;

#[cfg(debug_assertions)]
pub(crate) use kept::unread;

use std::time::Duration;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::failure;
use crate::identity::Classes;
use crate::number::{ms, whole};
use crate::thrown::made_by_factories;

pub(crate) use breaker::{
    Admission, AdmissionKind, Breaker, Outcome, OutcomeKind, UnreadableBreaker,
};
pub(crate) use bucket::{Bucket, Rate, Taken, Turn, UnreadableBucket};

/// The classes and enums of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .identity_class::<Backoff>()
        .identity_class::<Jitter>()
        .identity_class::<Draw>()
        .identity_class::<Target>()
        .identity_class::<Trip>()
        .enumeration::<AdmissionKind>()
        .enumeration::<OutcomeKind>()
        .identity_class::<Admission>()
        .identity_class::<Outcome>()
        .identity_class::<Breaker>()
        .identity_class::<UnreadableBreaker>()
        .identity_class::<Rate>()
        .identity_class::<Taken>()
        .identity_class::<Turn>()
        .identity_class::<Bucket>()
        .identity_class::<UnreadableBucket>()
}

/// The longest wait and the latest instant, in milliseconds: 2^53 − 1,
/// some 285,000 years, the most a TypeScript number holds exactly, so that
/// every language works a wait out alike.
const MOST_MILLISECONDS: i64 = (1 << 53) - 1;

/// What 32 bits hold: the most failures in a row, counts of a breaker,
/// bursts and costs of a bucket, and hashes of a target, as Rust counts
/// them.
const MOST_COUNT: i64 = 0xFFFF_FFFF;

/// The kind of a kept breaker or bucket that is none, in every language.
const UNREADABLE: &str = "unreadable";

/// `wait` milliseconds, where it is from 0 to [`MOST_MILLISECONDS`].
///
/// # Errors
///
/// A `ValueError` that names `what` where it is not.
fn millis(wait: i64, what: &str) -> Result<Duration, PhpException> {
    u64::try_from(wait)
        .ok()
        .filter(|_| wait <= MOST_MILLISECONDS)
        .map(Duration::from_millis)
        .ok_or_else(|| {
            failure::value_error(format!(
                "{what} is a count of milliseconds from 0 to {MOST_MILLISECONDS}, not {wait}"
            ))
        })
}

/// `count`, where it is from 0 to [`MOST_COUNT`].
///
/// # Errors
///
/// A `ValueError` that names `what` where it is not.
pub(crate) fn count(count: i64, what: &str) -> Result<u32, PhpException> {
    u32::try_from(count).map_err(|_| {
        failure::value_error(format!(
            "{what} is a count from 0 to {MOST_COUNT}, not {count}"
        ))
    })
}

/// `draw`, two random bytes read as a big-endian number.
///
/// # Errors
///
/// A `ValueError` where it is not from 0 to 65,535.
fn draw(draw: i64) -> Result<u16, PhpException> {
    u16::try_from(draw).map_err(|_| {
        failure::value_error(format!("a draw is a number from 0 to 65535, not {draw}"))
    })
}

/// `draw`, where there is one.
///
/// # Errors
///
/// As [`draw`].
pub(crate) fn drawn(drawn: Option<i64>) -> Result<Option<u16>, PhpException> {
    drawn.map(draw).transpose()
}

/// `instant`, milliseconds since 1970, as PHP's integer. The crate holds
/// every instant to [`MOST_MILLISECONDS`], past the latest year a date holds and long
/// before the most an integer holds; one that were past it would be the
/// most PHP holds.
fn instant(instant: u64) -> i64 {
    whole(instant)
}

/// How long to wait before trying again: `first` milliseconds after the
/// first failure, doubled after each failure in a row, up to `longest`.
///
/// A success starts the waits from the first again, so a client that was
/// served for an hour and failed waits as little as one that never failed.
/// One that keeps failing asks less and less often. With `jitter`, each
/// wait falls between half of it and all of it, worked out from a draw of
/// 16 bits, so clients that failed together do not all try again at once,
/// and every language waits alike for the same draw.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Backoff")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Backoff(lunarlight_backoff::Backoff);

#[php_impl]
impl Backoff {
    /// The longest wait, in milliseconds: 2^53 − 1, the most a TypeScript
    /// number holds exactly, so that both languages work a wait out alike.
    const MOST: i64 = MOST_MILLISECONDS;
    /// The most failures in a row a wait is asked for: what 32 bits hold,
    /// as in Rust.
    const MOST_FAILURES: i64 = MOST_COUNT;

    /// The wait after the first failure and the longest, in milliseconds,
    /// and whether each wait is jittered, which it is not where `jitter` is
    /// left out, as in every language. A longest shorter than the first is
    /// taken as the first.
    ///
    /// # Errors
    ///
    /// A `ValueError` where a wait is below 0 or above `MOST_MILLISECONDS`.
    #[php(defaults(jitter = false))]
    pub fn __construct(first: i64, longest: i64, jitter: bool) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_backoff::Backoff {
            first: millis(first, "the first wait")?,
            longest: millis(longest, "the longest wait")?,
            jitter,
        }))
    }

    /// A second at first, a minute at most, jittered: a client that lost
    /// its connection is back within a second, and a service that is down
    /// is asked once a minute by each client, spread across the minute.
    pub fn standard() -> Self {
        Self(lunarlight_backoff::Backoff::STANDARD)
    }

    /// The wait after the first failure, in milliseconds.
    #[php(getter)]
    pub fn get_first(&self) -> i64 {
        ms(self.0.first)
    }

    /// The longest wait, in milliseconds.
    #[php(getter)]
    pub fn get_longest(&self) -> i64 {
        ms(self.0.longest)
    }

    /// Whether each wait falls between half of it and all of it.
    #[php(getter)]
    pub fn get_jitter(&self) -> bool {
        self.0.jitter
    }

    /// The wait, in milliseconds, after `failures` failures in a row, less
    /// one: 0 for the first, moved by `draw` where it is jittered and there
    /// is a draw.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `failures` is below 0 or above `MOST_FAILURES`,
    /// or `draw` is not from 0 to 65,535.
    pub fn wait(&self, failures: i64, draw: Option<i64>) -> Result<i64, PhpException> {
        let failures = count(failures, "the failures in a row")?;
        Ok(ms(self.0.wait(failures, drawn(draw)?)))
    }
}

#[cfg(any(feature = "gateway", feature = "problem"))]
impl Backoff {
    /// The crate's backoff, as PHP holds it.
    #[cfg(feature = "problem")]
    pub(crate) const fn of(backoff: lunarlight_backoff::Backoff) -> Self {
        Self(backoff)
    }

    /// The crate's backoff this holds.
    pub(crate) const fn held(&self) -> lunarlight_backoff::Backoff {
        self.0
    }
}

/// How far, as a share of it, a wait is moved at random, shorter or
/// longer: a tenth moves a wait of a second to anywhere from 900 to 1,100
/// milliseconds.
///
/// It is for a wait the client chose. One the service named, in
/// `Retry-After` or anywhere else, is best waited as it is: the service has
/// already spread its clients as it chose.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Jitter")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Jitter(lunarlight_backoff::Jitter);

/// A tenth: what an object PHP makes with no constructor holds, which PHP
/// never makes of a final class of an extension.
impl Default for Jitter {
    fn default() -> Self {
        Self::tenth()
    }
}

#[php_impl]
impl Jitter {
    /// A tenth of the wait either way: enough to spread clients that failed
    /// together, and too little to change how long a run waits in all.
    pub fn tenth() -> Self {
        Self(lunarlight_backoff::Jitter::TENTH)
    }

    /// `percent` of the wait either way, where that is from none to all of
    /// it: a wait is never moved to below nothing. `null` otherwise.
    pub fn percent(percent: i64) -> Option<Self> {
        u8::try_from(percent)
            .ok()
            .and_then(lunarlight_backoff::Jitter::percent)
            .map(Self)
    }

    /// The share of the wait it moves it by, in percent.
    #[php(getter)]
    pub fn get_percent(&self) -> i64 {
        i64::from(self.0.get())
    }

    /// `wait` milliseconds, moved as `draw` says, and held to
    /// `Backoff::MOST`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `wait` is below 0 or above `Backoff::MOST`, or
    /// `draw` is not from 0 to 65,535.
    pub fn spread(&self, wait: i64, draw: i64) -> Result<i64, PhpException> {
        let wait = millis(wait, "the wait")?;
        Ok(ms(self.0.spread(wait, self::draw(draw)?)))
    }
}

/// The share of a wait a draw is. The draw is the caller's: two random
/// bytes read as a big-endian number, so the rule needs no source of its
/// own.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Draw")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Draw;

#[php_impl]
impl Draw {
    /// The share of `whole` milliseconds that `draw` is of 65,536, rounded
    /// down: from nothing for a draw of 0 to just short of all of it for
    /// one of 65,535.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `whole` is below 0 or above `Backoff::MOST`, or
    /// `draw` is not from 0 to 65,535.
    pub fn share(whole: i64, draw: i64) -> Result<i64, PhpException> {
        let whole = millis(whole, "the whole")?;
        Ok(ms(lunarlight_backoff::share(whole, self::draw(draw)?)))
    }
}

/// What a failure was about, such as the site a request asked a service
/// about, kept as the 32-bit FNV-1a hash of its UTF-8.
///
/// One site that makes a service fail says something about that site, not
/// about the service, so a breaker counts a failure about the target it
/// counted last once. A breaker holds the hash and not the text: it is the
/// same size for every target, and a store that keeps the breaker never
/// holds a host, an address or anything else the caller named.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Target")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Target(lunarlight_backoff::Target);

/// The hash of no name: what an object PHP makes with no constructor
/// holds, which PHP never makes of a final class of an extension.
impl Default for Target {
    fn default() -> Self {
        Self(lunarlight_backoff::Target::of(""))
    }
}

#[php_impl]
impl Target {
    /// The most a hash is: what 32 bits hold.
    const MOST: i64 = MOST_COUNT;

    /// The target `name` stands for, read as UTF-8 with each piece that is
    /// none as U+FFFD, as a text of every other language is.
    #[php(sensitive(name))]
    pub fn of(name: BinarySlice<u8>) -> Self {
        Self(lunarlight_backoff::Target::of(&String::from_utf8_lossy(
            name.into(),
        )))
    }

    /// The target whose hash is `hash`, as a breaker kept elsewhere holds
    /// it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `hash` is not from 0 to `MOST_MILLISECONDS`.
    pub fn hashed(hash: i64) -> Result<Self, PhpException> {
        let hash = u32::try_from(hash).map_err(|_| {
            failure::value_error(format!(
                "a target's hash is a number from 0 to {MOST_COUNT}, not {hash}"
            ))
        })?;
        Ok(Self(lunarlight_backoff::Target::hashed(hash)))
    }

    /// Its hash.
    #[php(getter)]
    pub fn get_hash(&self) -> i64 {
        i64::from(self.0.get())
    }
}

/// When a breaker opens and how long it stays open: what a breaker is held
/// to, written in code, while the breaker itself is kept in a store.
///
/// It opens after `failures` failures in a row, each about a target other
/// than the one before, and pauses for the `pause`'s waits: the first after
/// it opens, doubled each time it opens again without a success in between.
/// Once a pause is over one request at a time is let through as a trial,
/// which holds the breaker for at most `trial` milliseconds.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Trip")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Trip(lunarlight_backoff::Trip);

#[php_impl]
impl Trip {
    /// How many failures in a row open the breaker, none taken as one; how
    /// long it stays open; and how long a trial holds it, in milliseconds,
    /// none taken as one.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `failures` is not from 0 to
    /// `Backoff::MOST_FAILURES`, or `trial` from 0 to `Backoff::MOST`.
    pub fn __construct(failures: i64, pause: &Backoff, trial: i64) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_backoff::Trip {
            failures: count(failures, "the failures that open a breaker")?,
            pause: pause.0,
            trial: millis(trial, "a trial")?,
        }))
    }

    /// Five failures in a row, a pause of half a minute doubling to half an
    /// hour, jittered, and a minute for a trial: five, because a service
    /// that fails five different requests in a row is down rather than
    /// unlucky; half a minute, because a restart is over by then; half an
    /// hour, because a service down longer is the caller's to look into;
    /// jittered, because processes that each keep a breaker opened theirs
    /// at the same moment; and a minute, longer than a request is let take.
    pub fn standard() -> Self {
        Self(lunarlight_backoff::Trip::STANDARD)
    }

    /// How many failures in a row open the breaker.
    #[php(getter)]
    pub fn get_failures(&self) -> i64 {
        i64::from(self.0.failures)
    }

    /// How long it stays open: the first wait after it opens, the next
    /// after it opens again, and so on.
    #[php(getter)]
    pub fn get_pause(&self) -> Backoff {
        Backoff(self.0.pause)
    }

    /// How long a trial holds a half-open breaker, in milliseconds.
    #[php(getter)]
    pub fn get_trial(&self) -> i64 {
        ms(self.0.trial)
    }

    /// The longest pause, in milliseconds: the pause's longest, or its
    /// first where that is longer.
    pub fn longest(&self) -> i64 {
        ms(self.0.pause.longest.max(self.0.pause.first))
    }
}
