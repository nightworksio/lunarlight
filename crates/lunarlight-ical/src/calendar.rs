//! A `VCALENDAR`: the component a calendar file is, read and written whole.

use std::fmt;

use crate::error::{Error, Kind};
use crate::event::{EVENT, Event};
use crate::limits::Limits;
use crate::read::{CALENDAR, components};
use crate::tree::{Component, Property};
use crate::write::written;

/// A calendar: its own properties, such as who made it, and the events and
/// other components it holds.
#[derive(Clone, PartialEq, Eq)]
pub struct Calendar {
    component: Component,
}

impl Calendar {
    /// A calendar to be written, made by `product`, its `PRODID`, which RFC
    /// 5545 asks to be unique to the product and its maker, such as
    /// `-//Example//Shop//EN`. It says it is version 2.0, which every
    /// calendar since RFC 2445 is.
    #[must_use]
    pub fn new(product: &str) -> Self {
        Self {
            component: Component::new(CALENDAR)
                .with_property(Property::raw("VERSION", "2.0"))
                .with_property(Property::text("PRODID", product)),
        }
    }

    /// The one calendar `bytes` holds, read within `limits`.
    ///
    /// # Errors
    ///
    /// As [`read_all`](Self::read_all), and [`Kind::Several`] where the file
    /// holds more than one calendar, on the line the second begins.
    pub fn read(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        let mut calendars = Self::read_all(bytes, limits)?.into_iter();
        match (calendars.next(), calendars.next()) {
            (Some(calendar), None) => Ok(calendar),
            (_, second) => Err(Error::at(
                Kind::Several,
                second.and_then(|second| second.component.line()),
            )),
        }
    }

    /// Every calendar `bytes` holds, one after another as RFC 5545's stream
    /// writes them, read within `limits`.
    ///
    /// # Errors
    ///
    /// The [`Error`] that says which limit the file passed or what in it is
    /// not RFC 5545, and on which line.
    pub fn read_all(bytes: &[u8], limits: Limits) -> Result<Vec<Self>, Error> {
        Ok(components(bytes, limits)?
            .into_iter()
            .map(|component| Self { component })
            .collect())
    }

    /// The same calendar with `property` after its own properties, such as
    /// `METHOD` or `X-WR-CALNAME`.
    #[must_use]
    pub fn with_property(mut self, property: Property) -> Self {
        self.component = self.component.with_property(property);
        self
    }

    /// The same calendar holding `component` after the components it holds.
    #[must_use]
    pub fn with_component(mut self, component: Component) -> Self {
        self.component = self.component.with_component(component);
        self
    }

    /// The same calendar holding `event` after the components it holds.
    ///
    /// # Errors
    ///
    /// As [`Event::to_component`].
    pub fn with_event(self, event: &Event) -> Result<Self, Error> {
        Ok(self.with_component(event.to_component()?))
    }

    /// The component it is, its properties and all it holds.
    #[must_use]
    pub const fn component(&self) -> &Component {
        &self.component
    }

    /// Each event it holds, in order.
    ///
    /// # Errors
    ///
    /// As [`Event::read`], for the first event that cannot be read.
    pub fn events(&self) -> Result<Vec<Event>, Error> {
        self.component
            .components()
            .iter()
            .filter(|component| component.name() == EVENT)
            .map(Event::read)
            .collect()
    }

    /// The file it is written as: content lines folded at 75 octets of
    /// UTF-8, each ended with `\r\n`.
    ///
    /// # Errors
    ///
    /// [`Kind::Name`] where a name is not letters, digits and `-`, and
    /// [`Kind::Control`] where a value written as it is holds a control
    /// character but the tab.
    pub fn write(&self) -> Result<String, Error> {
        written(&self.component)
    }
}

/// What its component's `Debug` says: names and counts, never a value.
impl fmt::Debug for Calendar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Calendar").field(&self.component).finish()
    }
}

#[cfg(test)]
mod tests;
