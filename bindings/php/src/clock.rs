//! `Lunarlight\Clock\…`: the component, over its crate.
//!
//! `Clock` is the interface a component is told the time through: a
//! component that asks the operating system for the time cannot be tested
//! at a chosen instant, so the time is handed in. `SystemClock` tells the
//! host's time, as the crate's `SystemClock` reads it, and `StoppedClock`
//! stands still until it is set or moved, for a test. Each tells the time in
//! UTC, to the microsecond, as a `DateTimeImmutable`.
//!
//! Its one method is the one of PSR-20's `ClockInterface`, so one class of
//! an application's can be both. Nothing here promises that a later call
//! answers a later instant: a host steps its wall clock back, and a
//! component that measures how long something took compares two answers and
//! treats a negative difference as none.

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::{ClassFlags, DataType};
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock as Told;

use crate::{failure, time};

/// The interface, and the two clocks of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .interface::<PhpInterfaceClock>()
        .class::<SystemClock>()
        .class::<StoppedClock>()
}

/// The current instant, which a component is told by what an application
/// hands it.
#[php_interface]
#[php(name = "Lunarlight\\Clock\\Clock")]
pub trait Clock {
    /// The current instant.
    ///
    /// # Errors
    ///
    /// What the clock throws.
    fn now(&self) -> PhpResult<Date>;
}

/// A `DateTimeImmutable`, as a clock answers one: a PHP object of PHP's own
/// class, which the interface declares by its name.
pub struct Date(Zval);

impl IntoZval for Date {
    const TYPE: DataType = DataType::object("DateTimeImmutable");
    const NULLABLE: bool = false;

    fn set_zval(self, zval: &mut Zval, _: bool) -> ext_php_rs::error::Result<()> {
        *zval = self.0;
        Ok(())
    }
}

/// `at` as a `Date`.
///
/// # Errors
///
/// Whatever PHP throws for it.
fn dated(at: Timestamp) -> PhpResult<Date> {
    time::date(at).map(Date)
}

/// The time of the host, in UTC: the instant has no zone, and a caller that
/// needs one sets it.
#[php_class]
#[php(name = "Lunarlight\\Clock\\SystemClock")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct SystemClock;

#[php_impl]
impl SystemClock {
    /// The host's clock.
    pub fn __construct() -> Self {
        Self
    }
}

#[php_impl_interface]
impl Clock for SystemClock {
    fn now(&self) -> PhpResult<Date> {
        dated(lunarlight_clock::SystemClock.now())
    }
}

/// A clock that stands still until it is set or moved: for a test, which
/// has to know the time its code reads. It tells an instant the engines
/// read, from -9999-01-02T01:59:59Z to 9999-12-30T22:00:00.999999Z, to the
/// microsecond: one that is a time in every zone.
#[php_class]
#[php(name = "Lunarlight\\Clock\\StoppedClock")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct StoppedClock {
    at: Timestamp,
}

#[php_impl]
impl StoppedClock {
    /// A clock at `at`, a `DateTimeInterface`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date or its instant is outside the
    /// years a clock tells.
    pub fn __construct(at: &Zval) -> PhpResult<Self> {
        Ok(Self { at: read(at)? })
    }

    /// It tells `at` from now on, forwards or back, as a host does that sets
    /// its own clock.
    ///
    /// # Errors
    ///
    /// As the constructor's, and then it tells the time it told.
    pub fn set(&mut self, at: &Zval) -> PhpResult<()> {
        self.at = read(at)?;
        Ok(())
    }

    /// It tells the time `milliseconds` later, or earlier where that is
    /// below zero.
    ///
    /// # Errors
    ///
    /// A `ValueError` where that time is outside the years a clock tells,
    /// and then it tells the time it told.
    pub fn advance(&mut self, milliseconds: i64) -> PhpResult<()> {
        self.at = self
            .at
            .checked_add(SignedDuration::from_millis(milliseconds))
            .map_err(|_| failure::value_error("the time is outside the years the engine reads"))?;
        Ok(())
    }
}

/// The instant `at` names, which is a date: a stopped clock is never at the
/// time it is made, which `null` would be.
///
/// # Errors
///
/// A `TypeError` where `at` is no date or its instant is outside what the
/// engines read.
fn read(at: &Zval) -> PhpResult<Timestamp> {
    if at.is_null() {
        return Err(failure::type_error("a DateTimeInterface was expected"));
    }
    time::instant(Some(at))
}

#[php_impl_interface]
impl Clock for StoppedClock {
    fn now(&self) -> PhpResult<Date> {
        dated(self.at)
    }
}
