//! `Lunarlight\Units\Duration` and `Rate`: lengths of time and rates in
//! words, `30m` and `120/m`, and the `TimeUnit` they are counted in.

use core::num::NonZeroU32;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_units::time;

use super::{TimeError, whole};
use crate::number::count;
use crate::thrown::made_by_factories;
use crate::{enumeration, failure};

/// A unit of time, with one length and one symbol, its value. A month and
/// a year have no one length, so neither is a unit.
#[php_enum]
#[php(name = "Lunarlight\\Units\\TimeUnit")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    /// A millisecond.
    #[php(value = "ms")]
    Millisecond,
    /// A second.
    #[php(value = "s")]
    Second,
    /// A minute. Only the small letter: `M` is a month to some programs.
    #[php(value = "m")]
    Minute,
    /// An hour.
    #[php(value = "h")]
    Hour,
    /// A day of 24 hours.
    #[php(value = "d")]
    Day,
    /// A week of 7 days.
    #[php(value = "w")]
    Week,
}

impl TimeUnit {
    /// Every case, in the order they are declared.
    const ALL: [Self; 6] = [
        Self::Millisecond,
        Self::Second,
        Self::Minute,
        Self::Hour,
        Self::Day,
        Self::Week,
    ];

    /// The crate's unit this case is.
    pub(crate) const fn read(self) -> time::Unit {
        match self {
            Self::Millisecond => time::Unit::Millisecond,
            Self::Second => time::Unit::Second,
            Self::Minute => time::Unit::Minute,
            Self::Hour => time::Unit::Hour,
            Self::Day => time::Unit::Day,
            Self::Week => time::Unit::Week,
        }
    }

    /// The case the crate's unit is.
    const fn of(unit: time::Unit) -> Self {
        match unit {
            time::Unit::Millisecond => Self::Millisecond,
            time::Unit::Second => Self::Second,
            time::Unit::Minute => Self::Minute,
            time::Unit::Hour => Self::Hour,
            time::Unit::Day => Self::Day,
            time::Unit::Week => Self::Week,
        }
    }

    /// The case whose symbol is `symbol`, as the crate names the one a
    /// slip of a unit meant.
    pub(crate) fn named(symbol: &str) -> Option<Self> {
        enumeration::case_of(&Self::ALL, Self::symbol, &symbol)
    }

    /// Its symbol, the crate's name for it.
    const fn symbol(self) -> &'static str {
        self.read().name()
    }
}

/// Lengths of time in words, read and written as the crate reads and
/// writes them: a whole number and one symbol a unit, `30m`, and none in
/// another case, since `M` is a month to some programs. A length is a
/// count of whole milliseconds, at most `MOST_MILLISECONDS`, which every
/// language holds.
#[php_class]
#[php(name = "Lunarlight\\Units\\Duration")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Duration;

#[php_impl]
impl Duration {
    /// The most milliseconds a length of time is: 2⁵³ − 1, the most a
    /// JavaScript number holds whole, about 285,000 years.
    const MOST_MILLISECONDS: i64 = 9_007_199_254_740_991;

    /// The longest text `decimal()` reads, in bytes: a number a service
    /// names a wait with is a few dozen at most.
    const MOST_DECIMAL_BYTES: i64 = 128;

    /// The milliseconds `text` writes: a whole number and a unit's symbol,
    /// `30m` or `30 m`, ASCII white space allowed around both and between
    /// them.
    ///
    /// # Errors
    ///
    /// A `TimeError` that says why the text is no length of time.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>) -> Result<i64, PhpException> {
        let length = time::read(&String::from_utf8_lossy(text.into()));
        whole(length.map_err(TimeError::thrown)?.as_millis())
    }

    /// `milliseconds` in the largest unit that holds it whole, `90m` and
    /// not `1.5h`, so that `read()` reads it back as it was: none at all is
    /// `0s`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero or past `MOST_MILLISECONDS`,
    /// which `read()` refuses and no language writes.
    pub fn write(milliseconds: i64) -> Result<String, PhpException> {
        let length = count(milliseconds, "a length of time in milliseconds")?;
        let past = || failure::value_error(format!("{milliseconds} is no length this writes"));
        time::write(core::time::Duration::from_millis(length)).ok_or_else(past)
    }

    /// The nanoseconds `number` counts in `unit`, read exactly as it is
    /// written in decimal, a fraction and an exponent among it, as JSON
    /// writes a number, and a part of a nanosecond taken as a whole one:
    /// a wait a service names, `1.5` seconds or `2500.5` milliseconds. They
    /// are a decimal text, as more than PHP's integer holds may be asked
    /// for, or `null` for a text of more than `MOST_DECIMAL_BYTES`, one
    /// that is no such number, one below nothing, or one past 2⁶⁴ seconds.
    #[php(sensitive(number))]
    pub fn decimal(number: BinarySlice<u8>, unit: TimeUnit) -> Option<String> {
        let length = time::decimal(&String::from_utf8_lossy(number.into()), unit.read());
        length.map(|length| length.as_nanos().to_string())
    }
}

/// How many of something are allowed in a length of time: `120/m` is 120
/// in each minute. It is written as it was read, `120/m` and not `2/s`: the
/// unit says the window it is counted over. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Units\\Rate")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Rate(time::Rate);

/// One a second: what an object PHP makes with no constructor holds, which
/// PHP never makes of a final class of an extension.
impl Default for Rate {
    fn default() -> Self {
        Self(time::Rate::new(NonZeroU32::MIN, time::Unit::Second))
    }
}

#[php_impl]
impl Rate {
    /// The rate `text` writes: a whole count, a slash and a unit, ASCII
    /// white space allowed around each.
    ///
    /// # Errors
    ///
    /// A `TimeError` that says why the text is no rate.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        time::Rate::read(&String::from_utf8_lossy(text.into()))
            .map(Self)
            .map_err(TimeError::thrown)
    }

    /// How many, at least one.
    #[php(getter)]
    pub fn get_count(&self) -> i64 {
        i64::from(self.0.count().get())
    }

    /// In how long.
    #[php(getter)]
    pub fn get_per(&self) -> TimeUnit {
        TimeUnit::of(self.0.per())
    }

    /// Whether it allows more than `other` over any length of time: `3/s`
    /// exceeds `120/m`, and `2/s` does not.
    pub fn exceeds(&self, other: &Rate) -> bool {
        self.0.exceeds(&other.0)
    }

    /// The count, a slash and the unit: `120/m`.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}
