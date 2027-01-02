//! `Lunarlight\Backoff\Bucket`, a token bucket, with the `Rate` it is held
//! to and what taking from it came to.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use jiff::Timestamp;

use super::kept::{self, Members};
use super::{MOST_MILLISECONDS, UNREADABLE, count, millis, ms};
use crate::entries::{json_serializable, unexpected_value_exception};
use crate::thrown::{Made, made_by_factories, thrown_by_factories};
use crate::time;

/// How fast requests may go: `burst` at once, and one more each `every`
/// milliseconds.
///
/// A bucket and not a fixed gap between requests, because a caller that
/// has been quiet for a while has used none of its share, and may spend a
/// little of it at once without asking more over time than one request
/// each interval.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Rate")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Rate(lunarlight_backoff::Rate);

#[php_impl]
impl Rate {
    /// One request each `every` milliseconds, `burst` at once, one where it
    /// is left out. An interval of none paces nothing.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `every` is below 0 or above `Backoff::MOST`, or
    /// `burst` is not from 0 to 4,294,967,295.
    #[php(defaults(burst = 1))]
    pub fn __construct(every: i64, burst: i64) -> Result<Self, PhpException> {
        let every = lunarlight_backoff::Rate::every(millis(every, "an interval")?);
        Ok(Self(every.burst(count(burst, "a burst")?)))
    }

    /// No pace at all.
    pub fn unpaced() -> Self {
        Self(lunarlight_backoff::Rate::UNPACED)
    }

    /// How long the bucket takes to gain one request back, in
    /// milliseconds.
    #[php(getter)]
    pub fn get_every(&self) -> i64 {
        ms(self.0.every)
    }

    /// How many requests the bucket holds when it is full. A burst of none
    /// is taken as one: a bucket that holds nothing would let nothing
    /// through.
    #[php(getter)]
    pub fn get_burst(&self) -> i64 {
        i64::from(self.0.burst)
    }
}

/// What taking from a `Bucket` came to, with the bucket after it: the
/// bucket as it was where the cost was not let through, or was only asked
/// about.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Taken")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Taken {
    taken: lunarlight_backoff::Taken,
    bucket: lunarlight_backoff::Bucket,
}

/// What a full bucket answers of nothing taken: what an object PHP makes
/// with no constructor holds, which PHP never makes of a final class of an
/// extension.
impl Default for Taken {
    fn default() -> Self {
        let bucket = lunarlight_backoff::Bucket::FULL;
        let taken = bucket.peek(lunarlight_backoff::Rate::UNPACED, Timestamp::UNIX_EPOCH, 0);
        Self { taken, bucket }
    }
}

#[php_impl]
impl Taken {
    /// Whether the requests were let through.
    #[php(getter)]
    pub fn get_admitted(&self) -> bool {
        self.taken.admitted()
    }

    /// How many requests of a cost of one the bucket still holds after it.
    #[php(getter)]
    pub fn get_remaining(&self) -> i64 {
        i64::from(self.taken.remaining())
    }

    /// How long until the bucket holds as many as were asked, in
    /// milliseconds: none where they were let through, and `null` where it
    /// never will, because they are more than it holds full. A caller that
    /// refused a request says this in its `Retry-After`.
    #[php(getter)]
    pub fn get_wait(&self) -> Option<i64> {
        self.taken.wait().map(ms)
    }

    /// How long until the bucket is full again, in milliseconds, after what
    /// was let through: what a caller says in its rate limit's reset.
    #[php(getter)]
    pub fn get_full_in(&self) -> i64 {
        ms(self.taken.full_in())
    }

    /// The bucket after it, to be kept.
    #[php(getter)]
    pub fn get_bucket(&self) -> Bucket {
        Bucket(self.bucket)
    }
}

/// The turn a `Bucket` gave a request, with the bucket after it.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Turn")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Turn {
    wait: i64,
    bucket: lunarlight_backoff::Bucket,
}

/// A turn of no wait from a full bucket: what an object PHP makes with no
/// constructor holds, which PHP never makes of a final class of an
/// extension.
impl Default for Turn {
    fn default() -> Self {
        Self {
            wait: 0,
            bucket: lunarlight_backoff::Bucket::FULL,
        }
    }
}

#[php_impl]
impl Turn {
    /// How long the request waits for its turn, in milliseconds: none
    /// where the bucket held it.
    #[php(getter)]
    pub fn get_wait(&self) -> i64 {
        self.wait
    }

    /// The bucket after it, to be kept.
    #[php(getter)]
    pub fn get_bucket(&self) -> Bucket {
        Bucket(self.bucket)
    }
}

/// The member of a kept bucket: the instant it is full again.
const KEPT: Members = Members(&[("full_at_ms", MOST_MILLISECONDS, false)]);

/// A token bucket kept as one instant: when it is full again.
///
/// A bucket that let a request through is full again `every` later, and
/// one that let `n` through at once `n` of `every` later; a request is let
/// through while that instant is no more than the bucket's worth of
/// `every` ahead of the time it comes. So the whole bucket is that instant,
/// the same JSON in every language, `{ "full_at_ms" }`, and processes that
/// keep their buckets in one store share them. It never changes: `take()`
/// answers the bucket as it is after it, and a bucket shared through a
/// store is written back only where the store still holds what was read.
#[php_class]
#[php(name = "Lunarlight\\Backoff\\Bucket")]
#[php(implements(ce = json_serializable, stub = "\\JsonSerializable"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Bucket(lunarlight_backoff::Bucket);

/// A bucket that has let nothing through, full: what `full()` answers, and
/// what the object holds that PHP makes before it refuses `new`.
impl Default for Bucket {
    fn default() -> Self {
        Self::full()
    }
}

#[php_impl]
impl Bucket {
    /// A bucket that has let nothing through: full.
    pub fn full() -> Self {
        Self(lunarlight_backoff::Bucket::FULL)
    }

    /// The bucket a store kept as `kept`: the JSON object it was written
    /// as, decoded into an array.
    ///
    /// # Errors
    ///
    /// An `UnreadableBucket` where it is no bucket.
    #[php(sensitive(kept))]
    pub fn from_array(kept: &Zval) -> Result<Self, PhpException> {
        KEPT.read("bucket", kept)
            .map(Self)
            .map_err(|why| Made::new(UnreadableBucket::default(), why).thrown())
    }

    /// The bucket as a store keeps it, to be written as a JSON object.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn to_array(&self) -> Result<Zval, PhpException> {
        kept::written(&self.0)
    }

    /// What `json_encode` writes of it: the bucket as a store keeps it.
    ///
    /// # Errors
    ///
    /// As `toArray()`.
    pub fn json_serialize(&self) -> Result<Zval, PhpException> {
        self.to_array()
    }

    /// When it is full again, in milliseconds since 1970, where it is not
    /// full before then.
    #[php(getter)]
    pub fn get_full_at(&self) -> i64 {
        super::instant(self.0.full_at_ms())
    }

    /// Takes `cost` requests from it, one where it is left out, at the time
    /// `clock`, a `Lunarlight\Clock\Clock` or a PSR-20 `ClockInterface`,
    /// tells, as `rate` says, where it holds them, with the bucket after
    /// it: as it was where it does not. A cost of more than it holds full
    /// never goes; a rate that paces nothing lets everything through and
    /// changes nothing. PHP's own clock tells the time where none is given,
    /// and an instant before 1970 is 1970.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `cost` is not from 0 to 4,294,967,295; a
    /// `TypeError` where `clock` is neither or its `now()` answers no date;
    /// and what its `now()` throws, as it is.
    #[php(defaults(cost = 1))]
    pub fn take(
        &self,
        rate: &Rate,
        clock: Option<&Zval>,
        cost: i64,
    ) -> Result<Taken, PhpException> {
        let cost = count(cost, "a cost")?;
        let now = time::told(clock)?;
        let mut bucket = self.0;
        let taken = bucket.take(rate.0, now, cost);
        Ok(Taken { taken, bucket })
    }

    /// What `take()` would answer, with the bucket as it is.
    ///
    /// # Errors
    ///
    /// As `take()`.
    #[php(defaults(cost = 1))]
    pub fn peek(
        &self,
        rate: &Rate,
        clock: Option<&Zval>,
        cost: i64,
    ) -> Result<Taken, PhpException> {
        let cost = count(cost, "a cost")?;
        let now = time::told(clock)?;
        let taken = self.0.peek(rate.0, now, cost);
        Ok(Taken {
            taken,
            bucket: self.0,
        })
    }

    /// Takes the next turn from it at the time `clock` tells, as `rate`
    /// says, whether it holds a request or not, with the bucket after it.
    /// It never refuses: the turn waits until the bucket holds it, none
    /// where it does, so a sender that sends every request it is handed,
    /// each at its turn, takes them this way, in the order they came. A
    /// rate that paces nothing waits none and changes nothing.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `clock` is neither a `Lunarlight\Clock\Clock`
    /// nor a PSR-20 `ClockInterface` or its `now()` answers no date; and
    /// what its `now()` throws, as it is.
    pub fn turn(&self, rate: &Rate, clock: Option<&Zval>) -> Result<Turn, PhpException> {
        let now = time::told(clock)?;
        let mut bucket = self.0;
        let wait = ms(bucket.turn(rate.0, now));
        Ok(Turn { wait, bucket })
    }

    /// The bucket with `cost` requests given back, as `rate` counts them:
    /// requests it let through that were never served, because a limit
    /// after it refused them. Never fuller than full.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `cost` is not from 0 to 4,294,967,295.
    pub fn give_back(&self, rate: &Rate, cost: i64) -> Result<Self, PhpException> {
        let mut bucket = self.0;
        bucket.give_back(rate.0, count(cost, "a cost")?);
        Ok(Self(bucket))
    }
}

/// A kept bucket that is not one: not an object of its one member, or an
/// instant out of the range a bucket holds. Its kind is `unreadable` in
/// every language.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Backoff\\UnreadableBucket")]
#[php(extends(ce = unexpected_value_exception, stub = "\\UnexpectedValueException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct UnreadableBucket {
    kind: &'static str,
}

/// What every one holds, an object PHP makes with no constructor among
/// them, which PHP never makes of a final class of an extension.
impl Default for UnreadableBucket {
    fn default() -> Self {
        Self { kind: UNREADABLE }
    }
}

#[php_impl]
impl UnreadableBucket {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}
