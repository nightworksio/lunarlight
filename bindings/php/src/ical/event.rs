//! `Lunarlight\Ical\Event`: its identity, its times, what it says and
//! everything else it holds. What it says is behind methods, as anything may
//! be written in it, and no dump shows it.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::tree::{Holds, written};
use super::{Alarm, Component, Duration, IcalError, Period, Property, Rule, When, never_made};
use crate::number::{count, whole};
use crate::time;

/// Whether an event happens, by the word RFC 5545 writes.
#[php_enum]
#[php(name = "Lunarlight\\Ical\\Status")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// It may happen.
    #[php(value = "TENTATIVE")]
    Tentative,
    /// It happens.
    #[php(value = "CONFIRMED")]
    Confirmed,
    /// It does not happen.
    #[php(value = "CANCELLED")]
    Cancelled,
}

impl Status {
    /// The case the crate's value is.
    pub(super) const fn of(value: lunarlight_ical::Status) -> Self {
        match value {
            lunarlight_ical::Status::Tentative => Self::Tentative,
            lunarlight_ical::Status::Confirmed => Self::Confirmed,
            lunarlight_ical::Status::Cancelled => Self::Cancelled,
        }
    }
}

impl Status {
    /// The crate's value this case is.
    pub(super) const fn read(self) -> lunarlight_ical::Status {
        match self {
            Self::Tentative => lunarlight_ical::Status::Tentative,
            Self::Confirmed => lunarlight_ical::Status::Confirmed,
            Self::Cancelled => lunarlight_ical::Status::Cancelled,
        }
    }
}

/// Whether an event takes the time it is at, by the word RFC 5545 writes.
#[php_enum]
#[php(name = "Lunarlight\\Ical\\Transparency")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transparency {
    /// It takes the time.
    #[php(value = "OPAQUE")]
    Opaque,
    /// The time stays free.
    #[php(value = "TRANSPARENT")]
    Transparent,
}

impl Transparency {
    /// The case the crate's value is.
    pub(super) const fn of(value: lunarlight_ical::Transparency) -> Self {
        match value {
            lunarlight_ical::Transparency::Opaque => Self::Opaque,
            lunarlight_ical::Transparency::Transparent => Self::Transparent,
        }
    }
}

impl Transparency {
    /// The crate's value this case is.
    pub(super) const fn read(self) -> lunarlight_ical::Transparency {
        match self {
            Self::Opaque => lunarlight_ical::Transparency::Opaque,
            Self::Transparent => lunarlight_ical::Transparency::Transparent,
        }
    }
}

/// Which times of a recurring event an override replaces, by the word RFC
/// 5545 writes.
#[php_enum]
#[php(name = "Lunarlight\\Ical\\Range")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Range {
    /// The one time it names.
    #[php(value = "THIS")]
    This,
    /// That time and every later one.
    #[php(value = "THISANDFUTURE")]
    ThisAndFuture,
}

impl Range {
    /// The case the crate's value is.
    pub(super) const fn of(value: lunarlight_ical::Range) -> Self {
        match value {
            lunarlight_ical::Range::This => Self::This,
            lunarlight_ical::Range::ThisAndFuture => Self::ThisAndFuture,
        }
    }
}

impl Range {
    /// The crate's value this case is.
    pub(super) const fn read(self) -> lunarlight_ical::Range {
        match self {
            Self::This => lunarlight_ical::Range::This,
            Self::ThisAndFuture => lunarlight_ical::Range::ThisAndFuture,
        }
    }
}

/// A time an event happens at beside those its rules name: a start, which
/// lasts as long as the event does, or a period of its own.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Rdate")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Rdate(lunarlight_ical::Rdate);

#[php_impl]
impl Rdate {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// When it starts.
    #[php(getter)]
    pub fn get_start(&self) -> When {
        When(self.0.start().clone())
    }

    /// The period it is, where it has one of its own.
    #[php(getter)]
    pub fn get_period(&self) -> Option<Period> {
        match &self.0 {
            lunarlight_ical::Rdate::At(_) => None,
            lunarlight_ical::Rdate::During(period) => Some(Period(period.clone())),
        }
    }
}

/// An event. Each `with` answers a new event.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Event")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Event(pub(super) lunarlight_ical::Event);

#[php_impl]
impl Event {
    /// An event to be written: `uid`, the identity it keeps through every
    /// change, unique in the world, such as `<id>@<host>`, and `stamp`, the
    /// moment it is written.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `stamp` is no date, or is outside the years the
    /// engine reads.
    pub fn __construct(uid: &str, stamp: &Zval) -> Result<Self, PhpException> {
        let stamp = time::given(stamp)?;
        Ok(Self(lunarlight_ical::Event::new(uid, stamp)))
    }

    /// The event `component` holds, which is a `VEVENT`.
    ///
    /// # Errors
    ///
    /// An `IcalError` where a time it is placed by cannot be read.
    pub fn read(component: &Component) -> Result<Self, PhpException> {
        let event = lunarlight_ical::Event::read(&component.0);
        event.map(Self).map_err(IcalError::thrown)
    }

    /// The same event, raised to version `sequence`, so that a calendar
    /// replaces the event it holds.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `sequence` is below 0, or past what 32 bits hold.
    pub fn with_sequence(&self, sequence: i64) -> Result<Self, PhpException> {
        let sequence = count(sequence, "the version of an event")?;
        Ok(Self(self.0.clone().with_sequence(sequence)))
    }

    /// The same event, starting at `start`.
    pub fn with_start(&self, start: &When) -> Self {
        Self(self.0.clone().with_start(start.0.clone()))
    }

    /// The same event, ending at `end`, before which it lasts; for an event
    /// of whole days, the day after its last. It has no duration then.
    pub fn with_end(&self, end: &When) -> Self {
        Self(self.0.clone().with_end(end.0.clone()))
    }

    /// The same event, lasting `duration`. It has no end then.
    pub fn with_duration(&self, duration: &Duration) -> Self {
        Self(self.0.clone().with_duration(duration.0))
    }

    /// The same event with the title `summary`.
    #[php(sensitive(summary))]
    pub fn with_summary(&self, summary: &str) -> Self {
        Self(self.0.clone().with_summary(summary))
    }

    /// The same event with the text `description`.
    #[php(sensitive(description))]
    pub fn with_description(&self, description: &str) -> Self {
        Self(self.0.clone().with_description(description))
    }

    /// The same event at `location`.
    #[php(sensitive(location))]
    pub fn with_location(&self, location: &str) -> Self {
        Self(self.0.clone().with_location(location))
    }

    /// The same event with the page `url`, written as it is.
    #[php(sensitive(url))]
    pub fn with_url(&self, url: &str) -> Self {
        Self(self.0.clone().with_url(url))
    }

    /// The same event with `status`.
    pub fn with_status(&self, status: Status) -> Self {
        Self(self.0.clone().with_status(status.read()))
    }

    /// The same event with `transparency`.
    pub fn with_transparency(&self, transparency: Transparency) -> Self {
        Self(self.0.clone().with_transparency(transparency.read()))
    }

    /// The same event, repeating by `rule` beside its other rules.
    pub fn with_rule(&self, rule: &Rule) -> Self {
        Self(self.0.clone().with_rule(rule.0.clone()))
    }

    /// The same event, happening at `at` too, for its usual length.
    pub fn with_rdate(&self, at: &When) -> Self {
        let at = lunarlight_ical::Rdate::At(at.0.clone());
        Self(self.0.clone().with_rdate(at))
    }

    /// The same event, happening for `period` too.
    pub fn with_period(&self, period: &Period) -> Self {
        let period = lunarlight_ical::Rdate::During(period.0.clone());
        Self(self.0.clone().with_rdate(period))
    }

    /// The same event, not happening at `exdate`.
    pub fn with_exdate(&self, exdate: &When) -> Self {
        Self(self.0.clone().with_exdate(exdate.0.clone()))
    }

    /// The same event, an override of the time `at` of the recurring event of
    /// its `uid`, or of that time and every later one where `range` says so.
    pub fn with_recurrence_id(&self, at: &When, range: Option<Range>) -> Self {
        let range = range.map_or(lunarlight_ical::Range::This, Range::read);
        Self(self.0.clone().with_recurrence_id(at.0.clone(), range))
    }

    /// The same event with `property` after its other properties.
    pub fn with_property(&self, property: &Property) -> Self {
        Self(self.0.with_property_of(property))
    }

    /// The same event with `alarm` after its alarms.
    pub fn with_alarm(&self, alarm: &Alarm) -> Self {
        Self(self.0.clone().with_alarm(alarm.0.clone()))
    }

    /// The same event holding `component`.
    pub fn with_component(&self, component: &Component) -> Self {
        Self(self.0.with_component_of(component))
    }

    /// The component that writes it, a `VEVENT`.
    ///
    /// # Errors
    ///
    /// An `IcalError` of `Reason::Recurrence` where it has a rule but no
    /// start, or a time it recurs at that is not of its start's kind, which
    /// a reader refuses; and of `Reason::Year` where a time is outside the
    /// years 0 to 9999.
    pub fn to_component(&self) -> Result<Component, PhpException> {
        written(self.0.to_component())
    }

    /// Its identity, which every event has that RFC 5545 allows.
    pub fn uid(&self) -> Option<String> {
        self.0.uid().map(str::to_owned)
    }

    /// The moment it was written, its `DTSTAMP`.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_stamp(&self) -> Result<Option<Zval>, PhpException> {
        self.0.stamp().map(time::date).transpose()
    }

    /// Its version, which a change raises.
    #[php(getter)]
    pub fn get_sequence(&self) -> Option<i64> {
        self.0.sequence().map(i64::from)
    }

    /// When it starts.
    #[php(getter)]
    pub fn get_start(&self) -> Option<When> {
        self.0.start().cloned().map(When)
    }

    /// When it ends, where it says an end.
    #[php(getter)]
    pub fn get_end(&self) -> Option<When> {
        self.0.end().cloned().map(When)
    }

    /// How long it lasts, where it says a length.
    #[php(getter)]
    pub fn get_duration(&self) -> Option<Duration> {
        self.0.duration().map(Duration)
    }

    /// Whether it happens.
    #[php(getter)]
    pub fn get_status(&self) -> Option<Status> {
        self.0.status().map(Status::of)
    }

    /// Whether it takes its time.
    #[php(getter)]
    pub fn get_transparency(&self) -> Option<Transparency> {
        self.0.transparency().map(Transparency::of)
    }

    /// The time it overrides of a recurring event, where it does.
    #[php(getter)]
    pub fn get_recurrence_id(&self) -> Option<When> {
        let id = self.0.recurrence_id();
        id.map(|(at, _)| When(at.clone()))
    }

    /// Which times it overrides, where it does.
    #[php(getter)]
    pub fn get_range(&self) -> Option<Range> {
        self.0.recurrence_id().map(|(_, range)| Range::of(range))
    }

    /// Its title.
    pub fn summary(&self) -> Option<String> {
        self.0.summary().map(str::to_owned)
    }

    /// Its text.
    pub fn description(&self) -> Option<String> {
        self.0.description().map(str::to_owned)
    }

    /// Where it is.
    pub fn location(&self) -> Option<String> {
        self.0.location().map(str::to_owned)
    }

    /// Its page.
    pub fn url(&self) -> Option<String> {
        self.0.url().map(str::to_owned)
    }

    /// The rules it repeats by.
    pub fn rules(&self) -> Vec<Rule> {
        self.0.rules().iter().cloned().map(Rule).collect()
    }

    /// The times it happens at beside those its rules name.
    pub fn rdates(&self) -> Vec<Rdate> {
        self.0.rdates().iter().cloned().map(Rdate).collect()
    }

    /// The times it does not happen at.
    pub fn exdates(&self) -> Vec<When> {
        self.0.exdates().iter().cloned().map(When).collect()
    }

    /// Its alarms, in order.
    pub fn alarms(&self) -> Vec<Alarm> {
        self.0.alarms().iter().cloned().map(Alarm).collect()
    }

    /// Its other properties, as they are written, in order.
    pub fn extra(&self) -> Vec<Property> {
        Property::each(self.0.extra())
    }

    /// The other components it holds, in order.
    pub fn components(&self) -> Vec<Component> {
        Component::each(self.0.components())
    }

    /// The line its `BEGIN` was read from, or nothing for one that was made.
    #[php(getter)]
    pub fn get_line(&self) -> Option<i64> {
        self.0.line().map(whole)
    }
}
