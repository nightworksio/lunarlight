//! `Lunarlight\Ical\…`: iCalendar files (RFC 5545) read within bounds, asked
//! when their events happen, and written so that nothing in a value starts a
//! property of its own, over the crate.
//!
//! A calendar is a stranger's file, and its texts may be anything its author
//! wrote, a password to a meeting among them. So what a value says is behind
//! a method, no dump shows it, and an `IcalError` holds a line and a limit
//! alone. A time zone is read from the database the extension carries.

mod alarm;
mod busy;
mod calendar;
mod error;
mod event;
mod limits;
mod rule;
mod tree;
mod value;
mod window;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use alarm::{Alarm, Related, Trigger};
pub(crate) use busy::{Busy, BusyPeriod, BusyType, FreeBusy};
pub(crate) use calendar::{Calendar, Text};
pub(crate) use error::{IcalError, Reason};
pub(crate) use event::{Event, Range, Rdate, Status, Transparency};
pub(crate) use limits::Limits;
pub(crate) use rule::{ByDay, Frequency, Rule, Weekday};
pub(crate) use tree::{Component, Param, Property};
pub(crate) use value::{Duration, Form, Period, When};
pub(crate) use window::{Alarms, Expansion, Firing, Occurrence, Window};

use crate::thrown::never_made;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Form>()
        .enumeration::<Frequency>()
        .enumeration::<Weekday>()
        .enumeration::<Related>()
        .enumeration::<Status>()
        .enumeration::<Transparency>()
        .enumeration::<Range>()
        .enumeration::<BusyType>()
        .class::<IcalError>()
        .class::<Limits>()
        .class::<When>()
        .class::<Duration>()
        .class::<Period>()
        .class::<Param>()
        .class::<Property>()
        .class::<Component>()
        .class::<ByDay>()
        .class::<Rule>()
        .class::<Trigger>()
        .class::<Alarm>()
        .class::<Rdate>()
        .class::<Event>()
        .class::<BusyPeriod>()
        .class::<Busy>()
        .class::<FreeBusy>()
        .class::<Window>()
        .class::<Occurrence>()
        .class::<Expansion>()
        .class::<Firing>()
        .class::<Alarms>()
        .class::<Calendar>()
        .class::<Text>()
}
