//! `Lunarlight\Ical\Window`, the stretch a calendar is asked about, and what
//! it answers: an `Expansion` of `Occurrence`s, and the `Alarms` that fire,
//! each a `Firing`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use jiff::Timestamp;

use super::{Alarm, Event, IcalError, When, never_made};
use crate::number::whole;
use crate::time;
use crate::zone::zoned;

/// The instant `at` names: a date, or a whole number of nanoseconds from
/// 1970 in UTC. A bound a part of a microsecond past a time decides what is
/// in a window, and a date of PHP's holds no part of a microsecond, so the
/// nanoseconds name what no date can.
///
/// # Errors
///
/// A `TypeError` where `at` is neither, or is a date outside the years the
/// engine reads.
fn bound(at: &Zval) -> Result<Timestamp, PhpException> {
    // Every whole number of PHP's is within the years the engine reads.
    let counted = at.long().map(i128::from);
    match counted.and_then(|nanoseconds| Timestamp::from_nanosecond(nanoseconds).ok()) {
        Some(instant) => Ok(instant),
        None => time::given(at),
    }
}

/// The stretch of time a calendar is asked about, from its first instant to
/// the first after it.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Window")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Window(pub(super) lunarlight_ical::Window);

#[php_impl]
impl Window {
    /// The window from `from` to `until`, each a date or a whole number of
    /// nanoseconds from 1970 in UTC, which holds a part of a microsecond no
    /// date does. A time with no zone of its own is read on the clock of
    /// `floating`, a name of the time zone database, and of UTC where it is
    /// left out.
    ///
    /// # Errors
    ///
    /// A `TypeError` where either is neither, or is outside the years the
    /// engine reads, and a `ValueError` where the time zone database names no
    /// zone `floating`.
    pub fn __construct(
        from: &Zval,
        until: &Zval,
        floating: Option<&str>,
    ) -> Result<Self, PhpException> {
        let window = lunarlight_ical::Window::new(bound(from)?, bound(until)?);
        let zone = floating.map(zoned).transpose()?;
        Ok(Self(match zone {
            Some(zone) => window.floating(zone),
            None => window,
        }))
    }

    /// Its first instant.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_from(&self) -> Result<Zval, PhpException> {
        time::date(self.0.from())
    }

    /// The first instant after it.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_until(&self) -> Result<Zval, PhpException> {
        time::date(self.0.until())
    }
}

/// One time an event happens.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Occurrence")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Occurrence(lunarlight_ical::Occurrence);

#[php_impl]
impl Occurrence {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// When it starts, in the form its event writes.
    #[php(getter)]
    pub fn get_start(&self) -> When {
        When(self.0.start().clone())
    }

    /// When it ends, in the form its event writes.
    #[php(getter)]
    pub fn get_end(&self) -> When {
        When(self.0.end().clone())
    }

    /// The instant it starts at.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_starts(&self) -> Result<Zval, PhpException> {
        time::date(self.0.starts())
    }

    /// The instant it ends at.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_ends(&self) -> Result<Zval, PhpException> {
        time::date(self.0.ends())
    }

    /// The time that names it among its recurring event's, where it is one of
    /// a recurring event.
    #[php(getter)]
    pub fn get_recurrence_id(&self) -> Option<When> {
        self.0.recurrence_id().cloned().map(When)
    }

    /// The event it is of, or the override where one replaces it.
    pub fn event(&self) -> Event {
        Event(self.0.event().clone())
    }
}

/// The times a calendar's events happen within a window.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Expansion")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Expansion(pub(super) lunarlight_ical::Expansion);

#[php_impl]
impl Expansion {
    /// The most times one answer lists; past them it is cut short.
    const MOST_OCCURRENCES: i64 = 10_000;

    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The times, in the order they start.
    pub fn occurrences(&self) -> Vec<Occurrence> {
        let occurrences = self.0.occurrences().iter();
        occurrences.cloned().map(Occurrence).collect()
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

    /// The same, read strictly: refused where an event is passed over.
    ///
    /// # Errors
    ///
    /// An `IcalError`, why the first event of the file that cannot be read is
    /// not.
    pub fn strict(&self) -> Result<Self, PhpException> {
        let strict = self.0.clone().strict();
        strict.map(Self).map_err(IcalError::thrown)
    }

    /// Whether the bound of the work was met, so that times are missing.
    #[php(getter)]
    pub fn get_cut_short(&self) -> bool {
        self.0.cut_short()
    }
}

/// One instant an alarm fires at.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Firing")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Firing(lunarlight_ical::Firing);

#[php_impl]
impl Firing {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The instant.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_at(&self) -> Result<Zval, PhpException> {
        time::date(self.0.at())
    }

    /// The place of the alarm among its event's, from 0.
    #[php(getter)]
    pub fn get_index(&self) -> i64 {
        whole(self.0.index())
    }

    /// Which of its repeats it is, and 0 where it first fires.
    #[php(getter)]
    pub fn get_repeat(&self) -> i64 {
        i64::from(self.0.repeat())
    }

    /// The event the alarm is of.
    pub fn event(&self) -> Event {
        Event(self.0.event().clone())
    }

    /// The alarm.
    pub fn alarm(&self) -> Alarm {
        Alarm(self.0.alarm().clone())
    }

    /// The time of its event it is for, or nothing for an alarm set at a
    /// moment.
    pub fn occurrence(&self) -> Option<Occurrence> {
        self.0.occurrence().cloned().map(Occurrence)
    }
}

/// The instants a calendar's alarms fire at within a window.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Alarms")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Alarms(pub(super) lunarlight_ical::Alarms);

#[php_impl]
impl Alarms {
    /// The most firings one answer lists, the earliest; past them it is cut
    /// short.
    const MOST_FIRINGS: i64 = 10_000;

    /// The most instants one answer works out for its alarms, in the window
    /// or not, before it is cut short.
    const MOST_FIRINGS_TRIED: i64 = 1_000_000;

    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The firings, in order.
    pub fn fired(&self) -> Vec<Firing> {
        self.0.fired().iter().cloned().map(Firing).collect()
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

    /// The same, read strictly: refused where an event is passed over.
    ///
    /// # Errors
    ///
    /// An `IcalError`, why the first event of the file that cannot be read is
    /// not.
    pub fn strict(&self) -> Result<Self, PhpException> {
        let strict = self.0.clone().strict();
        strict.map(Self).map_err(IcalError::thrown)
    }

    /// Whether the bound of the work was met, so that firings are missing.
    #[php(getter)]
    pub fn get_cut_short(&self) -> bool {
        self.0.cut_short()
    }
}
