//! `Lunarlight\Ical\Calendar`, read, asked and written, and
//! `Lunarlight\Ical\Text`, how a line of one is folded and a text escaped.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use jiff::tz::TimeZone;

use super::tree::Holds;
use super::{
    Alarms, Busy, Component, Event, Expansion, FreeBusy, IcalError, Limits, Property, Window,
    never_made,
};
use crate::asked::Asked;
use crate::thrown::made_by_factories;

/// A calendar: its own properties, such as who made it, and the events and
/// other components it holds. Each `with` answers a new calendar.
///
/// A `TZID` is read as the calendar's own `VTIMEZONE` defines it, or else by
/// the time zone database. `$zones` says otherwise: a callable that is handed
/// the name as the calendar writes it, and answers the database's name for
/// it, or null where it is of no zone.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Calendar")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Calendar(lunarlight_ical::Calendar);

#[php_impl]
impl Calendar {
    /// A calendar to be written, made by `product`, its `PRODID`, unique to
    /// the product and its maker, such as `-//Example//Shop//EN`.
    pub fn __construct(product: &str) -> Self {
        Self(lunarlight_ical::Calendar::new(product))
    }

    /// The one calendar `bytes` holds, read within `limits`, the reader's own
    /// where they are left out.
    ///
    /// # Errors
    ///
    /// An `IcalError` that says which limit the file passed or what in it is
    /// not RFC 5545, and on which line; of `Reason::Several` where it holds
    /// more than one calendar.
    #[php(sensitive(bytes))]
    pub fn read(bytes: BinarySlice<u8>, limits: Option<&Limits>) -> Result<Self, PhpException> {
        let read = lunarlight_ical::Calendar::read(bytes.into(), Limits::or_own(limits));
        read.map(Self).map_err(IcalError::thrown)
    }

    /// Every calendar `bytes` holds, one after another, read within `limits`,
    /// the reader's own where they are left out.
    ///
    /// # Errors
    ///
    /// An `IcalError` that says which limit the file passed or what in it is
    /// not RFC 5545, and on which line.
    #[php(sensitive(bytes))]
    pub fn read_all(
        bytes: BinarySlice<u8>,
        limits: Option<&Limits>,
    ) -> Result<Vec<Self>, PhpException> {
        let read = lunarlight_ical::Calendar::read_all(bytes.into(), Limits::or_own(limits));
        read.map(|calendars| calendars.into_iter().map(Self).collect())
            .map_err(IcalError::thrown)
    }

    /// The same calendar with `property` after its own properties, such as
    /// `METHOD` or `X-WR-CALNAME`.
    pub fn with_property(&self, property: &Property) -> Self {
        Self(self.0.with_property_of(property))
    }

    /// The same calendar holding `component` after the components it holds.
    pub fn with_component(&self, component: &Component) -> Self {
        Self(self.0.with_component_of(component))
    }

    /// The same calendar holding `event` after the components it holds.
    ///
    /// # Errors
    ///
    /// An `IcalError` of `Reason::Recurrence` where it has a rule but no
    /// start, or a time it recurs at that is not of its start's kind, which
    /// a reader refuses; and of `Reason::Year` where a time is outside the
    /// years 0 to 9999.
    pub fn with_event(&self, event: &Event) -> Result<Self, PhpException> {
        let held = self.0.clone().with_event(&event.0);
        held.map(Self).map_err(IcalError::thrown)
    }

    /// The same calendar holding `freeBusy` after the components it holds.
    ///
    /// # Errors
    ///
    /// An `IcalError` of `Reason::Year` where a time is outside the years 0
    /// to 9999.
    pub fn with_free_busy(&self, freeBusy: &FreeBusy) -> Result<Self, PhpException> {
        let held = self.0.clone().with_free_busy(&freeBusy.0);
        held.map(Self).map_err(IcalError::thrown)
    }

    /// The same calendar with a `VTIMEZONE` for each zone its events name
    /// that it does not define, for the years their times are in.
    ///
    /// # Errors
    ///
    /// An `IcalError` of `Reason::Zone` where a name is of no zone, and of
    /// `Reason::Year` where a time is outside the years 0 to 9999; a
    /// `TypeError` where `zones` is no callable or answers neither null nor a
    /// string, and what it throws, as it is.
    pub fn with_time_zones(&self, zones: Option<&Zval>) -> Result<Self, PhpException> {
        zoned(zones, |lookup| self.0.clone().with_time_zones(lookup)).map(Self)
    }

    /// The component it is, its properties and all it holds.
    pub fn component(&self) -> Component {
        Component(self.0.component().clone())
    }

    /// The events it holds, each that can be read and why each other cannot.
    pub fn events(&self) -> Events {
        Events(self.0.events())
    }

    /// Each free/busy answer it holds, in order.
    ///
    /// # Errors
    ///
    /// An `IcalError` for the first that cannot be read.
    pub fn free_busy(&self) -> Result<Vec<FreeBusy>, PhpException> {
        let answers = self.0.free_busy();
        answers
            .map(|answers| answers.into_iter().map(FreeBusy).collect())
            .map_err(IcalError::thrown)
    }

    /// The times its events happen within `window`, in the order they start,
    /// each recurrence expanded on the wall clock of its start. An event that
    /// cannot be read, or that names a zone nobody knows, is passed over, and
    /// `unread` says why.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `zones` is no callable or answers neither null nor
    /// a string, and what it throws, as it is.
    pub fn occurrences(
        &self,
        window: &Window,
        zones: Option<&Zval>,
    ) -> Result<Expansion, PhpException> {
        zoned(zones, |lookup| Ok(self.0.occurrences(&window.0, lookup))).map(Expansion)
    }

    /// The instants its events' alarms fire at within `window`, in order, each
    /// with its repeats. A cancelled event's do not fire, and neither do
    /// those of an event `occurrences` passes over.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `zones` is no callable or answers neither null nor
    /// a string, and what it throws, as it is.
    pub fn alarms(&self, window: &Window, zones: Option<&Zval>) -> Result<Alarms, PhpException> {
        zoned(zones, |lookup| Ok(self.0.alarms(&window.0, lookup))).map(Alarms)
    }

    /// The stretches its events take within `window`: what a booking page
    /// leaves out of the times it offers. Nobody knows what time an event
    /// `occurrences` passes over takes, so `periods` then throws rather than
    /// call it free, and `atLeast` is what is known to be taken.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `zones` is no callable or answers neither null nor
    /// a string, and what it throws, as it is.
    pub fn busy(&self, window: &Window, zones: Option<&Zval>) -> Result<Busy, PhpException> {
        zoned(zones, |lookup| Ok(self.0.busy(&window.0, lookup))).map(Busy)
    }

    /// The file it is written as: content lines folded at 75 octets of UTF-8,
    /// each ended with `\r\n`.
    ///
    /// # Errors
    ///
    /// An `IcalError` of `Reason::Name` where a name is not letters, digits
    /// and `-`, and of `Reason::Control` where a value written as it is holds
    /// a control character but the tab.
    pub fn write(&self) -> Result<String, PhpException> {
        self.0.write().map_err(IcalError::thrown)
    }
}

/// The events of a calendar: each that can be read, in order, and why each
/// other cannot. A calendar holds the invitations of strangers, so one event
/// that cannot be read hides no other.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Events")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Events(lunarlight_ical::Events);

#[php_impl]
impl Events {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// Each event that can be read, in the order of the file.
    pub fn events(&self) -> Vec<Event> {
        self.0.events().iter().cloned().map(Event).collect()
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

    /// Every event, read strictly: refused where one is passed over.
    ///
    /// # Errors
    ///
    /// An `IcalError`, why the first event of the file that cannot be read is
    /// not.
    pub fn strict(&self) -> Result<Vec<Event>, PhpException> {
        let events = self.0.clone().strict().map_err(IcalError::thrown)?;
        Ok(events.into_iter().map(Event).collect())
    }
}

/// How a zone's name is looked up while a calendar is walked.
type Lookup<'a> = &'a dyn Fn(&str) -> Option<TimeZone>;

/// What a lookup of zones answered: the time zone database's name, or none.
#[derive(Default)]
struct Named(Option<String>);

/// What `work` makes with the lookup `zones` is, or with the time zone
/// database where it is left out.
///
/// # Errors
///
/// An `IcalError` for the crate's refusal, a `TypeError` where `zones` is no
/// callable or answers neither null nor a string, and what it throws.
fn zoned<T>(
    zones: Option<&Zval>,
    work: impl FnOnce(Lookup<'_>) -> Result<T, lunarlight_ical::Error>,
) -> Result<T, PhpException> {
    let Some(zones) = zones.filter(|zones| !zones.is_null()) else {
        return work(&|name| TimeZone::get(name).ok()).map_err(IcalError::thrown);
    };
    let asked = Asked::of(
        zones,
        "a lookup of zones is a callable that is handed a name",
    )?;
    let made = work(&|name| {
        let Named(known) = asked.ask(&name, named, "a lookup of zones answers null or a string");
        known.and_then(|known| TimeZone::get(&known).ok())
    });
    asked.answered(made)?.map_err(IcalError::thrown)
}

/// What a lookup answered, null or a string, and none where it is neither.
fn named(answer: &Zval) -> Option<Named> {
    if answer.is_null() {
        return Some(Named(None));
    }
    answer.str().map(|name| Named(Some(name.to_owned())))
}

/// How a content line is folded and a text escaped, for a caller that writes
/// one itself. Of static methods alone.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Text")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Text;

#[php_impl]
impl Text {
    /// The most octets of UTF-8 a piece of a folded line has.
    const MOST_LINE_OCTETS: i64 = 75;

    /// The most values a written `FREEBUSY`, or a zone's `RDATE`, holds; a
    /// longer list is written as several properties, so that no line passes
    /// the one a reader reads.
    const MOST_VALUES_OF_A_PROPERTY: i64 = 50;

    /// `text` as a value of type `TEXT` writes it, so that nothing in it ends
    /// its line.
    #[php(sensitive(text))]
    pub fn escaped(text: &str) -> String {
        lunarlight_ical::escaped(text)
    }

    /// The text the value `value` says.
    #[php(sensitive(value))]
    pub fn unescaped(value: &str) -> String {
        lunarlight_ical::unescaped(value)
    }

    /// `line` folded: a break before each character that would take a piece
    /// past `Text::MOST_LINE_OCTETS`.
    #[php(sensitive(line))]
    pub fn fold(line: &str) -> String {
        lunarlight_ical::fold(line)
    }
}
