//! `Lunarlight\Ical\FreeBusy`, a calendar's answer of when it is busy, the
//! `BusyPeriod`s it lists, and `Busy`, those a calendar's events take.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::tree::{Holds, written};
use super::{Component, IcalError, Property, never_made};
use crate::number::whole;
use crate::time;

/// How a stretch of time is taken, by the word RFC 5545 writes.
#[php_enum]
#[php(name = "Lunarlight\\Ical\\BusyType")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusyType {
    /// The time is free.
    #[php(value = "FREE")]
    Free,
    /// The time is taken.
    #[php(value = "BUSY")]
    Busy,
    /// The time is not to be had, whatever is in it.
    #[php(value = "BUSY-UNAVAILABLE")]
    BusyUnavailable,
    /// The time may be taken.
    #[php(value = "BUSY-TENTATIVE")]
    BusyTentative,
}

impl BusyType {
    /// The case the crate's value is.
    pub(super) const fn of(value: lunarlight_ical::BusyType) -> Self {
        match value {
            lunarlight_ical::BusyType::Free => Self::Free,
            lunarlight_ical::BusyType::Busy => Self::Busy,
            lunarlight_ical::BusyType::BusyUnavailable => Self::BusyUnavailable,
            lunarlight_ical::BusyType::BusyTentative => Self::BusyTentative,
        }
    }
}

impl BusyType {
    /// The crate's value this case is.
    pub(super) const fn read(self) -> lunarlight_ical::BusyType {
        match self {
            Self::Free => lunarlight_ical::BusyType::Free,
            Self::Busy => lunarlight_ical::BusyType::Busy,
            Self::BusyUnavailable => lunarlight_ical::BusyType::BusyUnavailable,
            Self::BusyTentative => lunarlight_ical::BusyType::BusyTentative,
        }
    }
}

/// A stretch of time and how it is taken.
#[php_class]
#[php(name = "Lunarlight\\Ical\\BusyPeriod")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct BusyPeriod(pub(super) lunarlight_ical::BusyPeriod);

#[php_impl]
impl BusyPeriod {
    /// The stretch from `from` to `until`, taken as `kind` says.
    ///
    /// # Errors
    ///
    /// A `TypeError` where either is no date, or is outside the years the
    /// engine reads.
    pub fn __construct(kind: BusyType, from: &Zval, until: &Zval) -> Result<Self, PhpException> {
        let (from, until) = (time::given(from)?, time::given(until)?);
        let period = lunarlight_ical::BusyPeriod::new(kind.read(), from, until);
        Ok(Self(period))
    }

    /// How it is taken.
    #[php(getter)]
    pub fn get_kind(&self) -> BusyType {
        BusyType::of(self.0.kind())
    }

    /// When it starts.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_from(&self) -> Result<Zval, PhpException> {
        time::date(self.0.from())
    }

    /// When it ends, the first instant after it.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_until(&self) -> Result<Zval, PhpException> {
        time::date(self.0.until())
    }

    /// When it starts, in nanoseconds from 1970, which holds a part of a
    /// microsecond `from` does not: a stretch cut to a window ends where the
    /// window does. `null` where an int holds no such number, before 1677 or
    /// after 2262.
    #[php(getter)]
    pub fn get_from_nanoseconds(&self) -> Option<i64> {
        i64::try_from(self.0.from().as_nanosecond()).ok()
    }

    /// When it ends, in nanoseconds from 1970, as `fromNanoseconds` is.
    #[php(getter)]
    pub fn get_until_nanoseconds(&self) -> Option<i64> {
        i64::try_from(self.0.until().as_nanosecond()).ok()
    }
}

/// The stretches a calendar's events take within a window, those of one type
/// that overlap or touch merged into one.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Busy")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Busy(pub(super) lunarlight_ical::Busy);

#[php_impl]
impl Busy {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The stretches, in the order they start: all of them, so that what is
    /// in none of them is free.
    ///
    /// # Errors
    ///
    /// An `IcalError` where one may be missing: why the first event of the
    /// file that cannot be read is not, or of `Reason::CutShort` where the
    /// bound of the work was met.
    pub fn periods(&self) -> Result<Vec<BusyPeriod>, PhpException> {
        let periods = self.0.periods().map_err(IcalError::thrown)?;
        Ok(periods.iter().copied().map(BusyPeriod).collect())
    }

    /// The stretches known to be taken, whatever is missing. Where `unread`
    /// has any, or it is `cutShort`, a time in none of them may be taken too,
    /// and is not to be called free without saying so.
    pub fn at_least(&self) -> Vec<BusyPeriod> {
        self.0.at_least().iter().copied().map(BusyPeriod).collect()
    }

    /// Why each event that is passed over cannot be read, an `IcalError`
    /// each, with its line, in the order of the file.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the list.
    #[php(getter)]
    pub fn get_unread(&self) -> Result<Zval, PhpException> {
        IcalError::listed(self.0.unread())
    }

    /// Whether the bound of the work was met, so that stretches may be
    /// missing.
    #[php(getter)]
    pub fn get_cut_short(&self) -> bool {
        self.0.cut_short()
    }
}

/// A calendar's answer of when it is busy, a `VFREEBUSY`. Each `with` answers
/// a new one.
#[php_class]
#[php(name = "Lunarlight\\Ical\\FreeBusy")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct FreeBusy(pub(super) lunarlight_ical::FreeBusy);

#[php_impl]
impl FreeBusy {
    /// An answer to be written: `uid`, its identity, and `stamp`, the moment
    /// it is written.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `stamp` is no date, or is outside the years the
    /// engine reads.
    pub fn __construct(uid: &str, stamp: &Zval) -> Result<Self, PhpException> {
        let stamp = time::given(stamp)?;
        Ok(Self(lunarlight_ical::FreeBusy::new(uid, stamp)))
    }

    /// The answer `component` holds, which is a `VFREEBUSY`.
    ///
    /// # Errors
    ///
    /// An `IcalError` where a time of it cannot be read.
    pub fn read(component: &Component) -> Result<Self, PhpException> {
        let answer = lunarlight_ical::FreeBusy::read(&component.0);
        answer.map(Self).map_err(IcalError::thrown)
    }

    /// The same answer, for the time from `start` on.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `start` is no date, or is outside the years the
    /// engine reads.
    pub fn with_start(&self, start: &Zval) -> Result<Self, PhpException> {
        Ok(Self(self.0.clone().with_start(time::given(start)?)))
    }

    /// The same answer, for the time before `end`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `end` is no date, or is outside the years the
    /// engine reads.
    pub fn with_end(&self, end: &Zval) -> Result<Self, PhpException> {
        Ok(Self(self.0.clone().with_end(time::given(end)?)))
    }

    /// The same answer with `period` after its stretches.
    pub fn with_period(&self, period: &BusyPeriod) -> Self {
        Self(self.0.clone().with_period(period.0))
    }

    /// The same answer with `property` after its other properties.
    pub fn with_property(&self, property: &Property) -> Self {
        Self(self.0.with_property_of(property))
    }

    /// The same answer holding `component`.
    pub fn with_component(&self, component: &Component) -> Self {
        Self(self.0.with_component_of(component))
    }

    /// The component that writes it, a `VFREEBUSY`.
    ///
    /// # Errors
    ///
    /// An `IcalError` of `Reason::Year` where a time is outside the years 0
    /// to 9999.
    pub fn to_component(&self) -> Result<Component, PhpException> {
        written(self.0.to_component())
    }

    /// Its identity.
    pub fn uid(&self) -> Option<String> {
        self.0.uid().map(str::to_owned)
    }

    /// The moment it was written.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_stamp(&self) -> Result<Option<Zval>, PhpException> {
        self.0.stamp().map(time::date).transpose()
    }

    /// The start of the time it answers for.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_start(&self) -> Result<Option<Zval>, PhpException> {
        self.0.start().map(time::date).transpose()
    }

    /// The end of the time it answers for.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_end(&self) -> Result<Option<Zval>, PhpException> {
        self.0.end().map(time::date).transpose()
    }

    /// The stretches it lists, in order.
    pub fn periods(&self) -> Vec<BusyPeriod> {
        self.0.periods().iter().copied().map(BusyPeriod).collect()
    }

    /// Its other properties, as they are written, in order.
    pub fn extra(&self) -> Vec<Property> {
        Property::each(self.0.extra())
    }

    /// The components it holds, in order.
    pub fn components(&self) -> Vec<Component> {
        Component::each(self.0.components())
    }

    /// The line its `BEGIN` was read from, or nothing for one that was made.
    #[php(getter)]
    pub fn get_line(&self) -> Option<i64> {
        self.0.line().map(whole)
    }
}
