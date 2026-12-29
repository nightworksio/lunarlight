//! `Lunarlight\Ical\Alarm`, a reminder an event holds, and the `Trigger`
//! that says when it fires.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::tree::Holds;
use super::{Component, Duration, Property, never_made};
use crate::number::{count as counted, whole};
use crate::time;

/// Which end of its event's time an alarm is set from, by the word RFC 5545
/// writes.
#[php_enum]
#[php(name = "Lunarlight\\Ical\\Related")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Related {
    /// Its start.
    #[php(value = "START")]
    Start,
    /// Its end.
    #[php(value = "END")]
    End,
}

impl Related {
    /// The case the crate's value is.
    pub(super) const fn of(value: lunarlight_ical::Related) -> Self {
        match value {
            lunarlight_ical::Related::Start => Self::Start,
            lunarlight_ical::Related::End => Self::End,
        }
    }
}

impl Related {
    /// The crate's value this case is.
    pub(super) const fn read(self) -> lunarlight_ical::Related {
        match self {
            Self::Start => lunarlight_ical::Related::Start,
            Self::End => lunarlight_ical::Related::End,
        }
    }
}

/// When an alarm fires: a length before or after its event's start or end, or
/// a moment.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Trigger")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Trigger(lunarlight_ical::Trigger);

#[php_impl]
impl Trigger {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// `offset` before, where it is negative, or after the start of each time
    /// its event happens, or its end where `related` says so.
    pub fn relative(offset: &Duration, related: Option<Related>) -> Self {
        let related = related.map_or(lunarlight_ical::Related::Start, Related::read);
        let offset = offset.0;
        Self(lunarlight_ical::Trigger::Relative { offset, related })
    }

    /// The moment `moment`, the same for every time the event happens.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `moment` is no date, or is outside the years the
    /// engine reads.
    pub fn at(moment: &Zval) -> Result<Self, PhpException> {
        time::given(moment).map(|at| Self(lunarlight_ical::Trigger::At(at)))
    }

    /// How long before or after it fires, where it is set from its event's
    /// time.
    #[php(getter)]
    pub fn get_offset(&self) -> Option<Duration> {
        match self.0 {
            lunarlight_ical::Trigger::Relative { offset, .. } => Some(Duration(offset)),
            lunarlight_ical::Trigger::At(_) => None,
        }
    }

    /// Which end of its event's time it is set from, where it is set from
    /// one.
    #[php(getter)]
    pub fn get_related(&self) -> Option<Related> {
        match self.0 {
            lunarlight_ical::Trigger::Relative { related, .. } => Some(Related::of(related)),
            lunarlight_ical::Trigger::At(_) => None,
        }
    }

    /// The moment it fires at, where it is set at one.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_moment(&self) -> Result<Option<Zval>, PhpException> {
        match self.0 {
            lunarlight_ical::Trigger::Relative { .. } => Ok(None),
            lunarlight_ical::Trigger::At(at) => time::date(at).map(Some),
        }
    }
}

/// An alarm: what it does, when it fires, how often it fires again, what it
/// says, and everything else it holds. Each `with` answers a new alarm.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Alarm")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Alarm(pub(super) lunarlight_ical::Alarm);

#[php_impl]
impl Alarm {
    /// An alarm that does `action` when `trigger` says: `DISPLAY`, `AUDIO` or
    /// `EMAIL`, in any case, or a word of one program's own.
    pub fn __construct(action: &str, trigger: &Trigger) -> Self {
        let action = lunarlight_ical::Action::from_word(action);
        Self(lunarlight_ical::Alarm::new(action, trigger.0))
    }

    /// The same alarm, firing `count` times more after it first fires,
    /// `every` apart. A length back is taken as the same length forward.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `count` is below 0, or past what 32 bits hold.
    pub fn with_repeat(&self, count: i64, every: &Duration) -> Result<Self, PhpException> {
        let count = counted(count, "the repeats of an alarm")?;
        Ok(Self(self.0.clone().with_repeat(count, every.0)))
    }

    /// The same alarm with the subject `summary`, which an `EMAIL` sends.
    #[php(sensitive(summary))]
    pub fn with_summary(&self, summary: &str) -> Self {
        Self(self.0.clone().with_summary(summary))
    }

    /// The same alarm with the text `description`, which a `DISPLAY` shows
    /// and an `EMAIL` sends.
    #[php(sensitive(description))]
    pub fn with_description(&self, description: &str) -> Self {
        Self(self.0.clone().with_description(description))
    }

    /// The same alarm with `property` after its other properties, such as an
    /// `ATTENDEE` an `EMAIL` is sent to.
    pub fn with_property(&self, property: &Property) -> Self {
        Self(self.0.with_property_of(property))
    }

    /// The same alarm holding `component`.
    pub fn with_component(&self, component: &Component) -> Self {
        Self(self.0.with_component_of(component))
    }

    /// What it does: the word RFC 5545 writes, in upper case.
    pub fn action(&self) -> String {
        self.0.action().word().to_owned()
    }

    /// When it fires.
    #[php(getter)]
    pub fn get_trigger(&self) -> Trigger {
        Trigger(*self.0.trigger())
    }

    /// How many times more it fires after it first does, where it repeats.
    #[php(getter)]
    pub fn get_repeat(&self) -> Option<i64> {
        self.0.repeat().map(|(count, _)| i64::from(count))
    }

    /// How far apart its repeats are, where it repeats.
    #[php(getter)]
    pub fn get_every(&self) -> Option<Duration> {
        self.0.repeat().map(|(_, every)| Duration(every))
    }

    /// Its subject.
    pub fn summary(&self) -> Option<String> {
        self.0.summary().map(str::to_owned)
    }

    /// Its text.
    pub fn description(&self) -> Option<String> {
        self.0.description().map(str::to_owned)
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
