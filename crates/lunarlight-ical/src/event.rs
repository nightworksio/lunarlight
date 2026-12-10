//! A `VEVENT`: something that happens at a time, read into its parts and
//! written from them.

use std::fmt;

use jiff::Timestamp;

use crate::error::{Error, Kind};
use crate::tree::{Component, Property};
use crate::value::{Duration, When, written_utc};

/// The name of an event's component.
pub(crate) const EVENT: &str = "VEVENT";

/// Whether an event is sure to happen, as `STATUS` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// `TENTATIVE`: it may happen.
    Tentative,
    /// `CONFIRMED`: it happens.
    Confirmed,
    /// `CANCELLED`: it does not happen, and takes no time.
    Cancelled,
}

impl Status {
    /// Every status, in the order RFC 5545 lists them.
    pub const ALL: [Self; 3] = [Self::Tentative, Self::Confirmed, Self::Cancelled];

    /// The word RFC 5545 writes it as, in upper case.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Tentative => "TENTATIVE",
            Self::Confirmed => "CONFIRMED",
            Self::Cancelled => "CANCELLED",
        }
    }
}

/// Whether an event takes the time it is at, as `TRANSP` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Transparency {
    /// `OPAQUE`: the time is taken, and shows as busy.
    Opaque,
    /// `TRANSPARENT`: a note at a time, which leaves it free.
    Transparent,
}

impl Transparency {
    /// Both, in the order RFC 5545 lists them.
    pub const ALL: [Self; 2] = [Self::Opaque, Self::Transparent];

    /// The word RFC 5545 writes it as, in upper case.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Opaque => "OPAQUE",
            Self::Transparent => "TRANSPARENT",
        }
    }
}

/// The one of `all` whose word `value` is, in any case.
fn worded<T: Copy>(all: &[T], word: impl Fn(T) -> &'static str, value: &str) -> Option<T> {
    all.iter()
        .copied()
        .find(|each| word(*each).eq_ignore_ascii_case(value))
}

/// An event: its identity, its times, what it says, and everything else it
/// holds.
///
/// The properties an event is typed by are read into its parts, and every
/// other one is kept in [`extra`](Self::extra) as it is written, in order,
/// with every component it holds, such as an alarm, in
/// [`components`](Self::components). A typed property that cannot be read,
/// a `STATUS` of a word RFC 5545 does not name or a second `SUMMARY`, is
/// kept there too, as written, rather than lost; only the times an event is
/// placed by are refused where they cannot be read.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Event {
    uid: Option<String>,
    stamp: Option<Timestamp>,
    sequence: Option<u32>,
    start: Option<When>,
    end: Option<When>,
    duration: Option<Duration>,
    summary: Option<String>,
    description: Option<String>,
    location: Option<String>,
    url: Option<String>,
    status: Option<Status>,
    transparency: Option<Transparency>,
    extra: Vec<Property>,
    components: Vec<Component>,
    line: Option<usize>,
}

impl Event {
    /// An event to be written: `uid`, the identity it keeps through every
    /// change, which is unique in the world, such as `<id>@<host>`, so that
    /// a calendar that reads it again updates it rather than adding one;
    /// and `stamp`, the moment it is written, its `DTSTAMP`.
    #[must_use]
    pub fn new(uid: &str, stamp: Timestamp) -> Self {
        Self {
            uid: Some(uid.to_owned()),
            stamp: Some(stamp),
            ..Self::default()
        }
    }

    /// The same event, raised to version `sequence`: a change sent as a
    /// file raises it, so that a calendar replaces the event it holds.
    #[must_use]
    pub const fn with_sequence(mut self, sequence: u32) -> Self {
        self.sequence = Some(sequence);
        self
    }

    /// The same event, starting at `start`.
    #[must_use]
    pub fn with_start(mut self, start: When) -> Self {
        self.start = Some(start);
        self
    }

    /// The same event, ending at `end`, before which it lasts; for an event
    /// of whole days, the day after its last. An event ends by an end or by
    /// a duration, so it has no duration.
    #[must_use]
    pub fn with_end(mut self, end: When) -> Self {
        self.end = Some(end);
        self.duration = None;
        self
    }

    /// The same event, lasting `duration` from its start. An event ends by
    /// an end or by a duration, so it has no end.
    #[must_use]
    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self.end = None;
        self
    }

    /// The same event with the title `summary`.
    #[must_use]
    pub fn with_summary(mut self, summary: &str) -> Self {
        self.summary = Some(summary.to_owned());
        self
    }

    /// The same event with the text `description`.
    #[must_use]
    pub fn with_description(mut self, description: &str) -> Self {
        self.description = Some(description.to_owned());
        self
    }

    /// The same event at the place `location`.
    #[must_use]
    pub fn with_location(mut self, location: &str) -> Self {
        self.location = Some(location.to_owned());
        self
    }

    /// The same event with the page `url` of what it stands for.
    #[must_use]
    pub fn with_url(mut self, url: &str) -> Self {
        self.url = Some(url.to_owned());
        self
    }

    /// The same event with the status `status`.
    #[must_use]
    pub const fn with_status(mut self, status: Status) -> Self {
        self.status = Some(status);
        self
    }

    /// The same event, taking its time or leaving it free.
    #[must_use]
    pub const fn with_transparency(mut self, transparency: Transparency) -> Self {
        self.transparency = Some(transparency);
        self
    }

    /// The same event with `property` after its other properties, written
    /// after the ones it is typed by.
    #[must_use]
    pub fn with_property(mut self, property: Property) -> Self {
        self.extra.push(property);
        self
    }

    /// The same event holding `component`, such as an alarm.
    #[must_use]
    pub fn with_component(mut self, component: Component) -> Self {
        self.components.push(component);
        self
    }

    /// The event `component` holds, which is a `VEVENT`.
    ///
    /// # Errors
    ///
    /// [`Kind::Value`] where a `DTSTART`, a `DTEND` or a `DURATION` cannot
    /// be read or is given twice, and [`Kind::EndAndDuration`] where it has
    /// both of the last two, each on the line of the property.
    pub fn read(component: &Component) -> Result<Self, Error> {
        let mut event = Self {
            line: component.line(),
            components: component.components().to_vec(),
            ..Self::default()
        };
        for property in component.properties() {
            if !event.typed(property)? {
                event.extra.push(property.clone());
            }
        }
        if event.end.is_some() && event.duration.is_some() {
            let line = component
                .find_all("DTEND")
                .chain(component.find_all("DURATION"))
                .filter_map(Property::line)
                .max();
            return Err(Error::at(Kind::EndAndDuration, line));
        }
        Ok(event)
    }

    /// Reads `property` into the part it types, and answers whether it
    /// did; a second of a part, or one that is not its type, is left.
    fn typed(&mut self, property: &Property) -> Result<bool, Error> {
        let refused = || Error::at(Kind::Value, property.line());
        let typed = match property.name() {
            "DTSTART" | "DTEND" => {
                let slot = if property.name() == "DTSTART" {
                    &mut self.start
                } else {
                    &mut self.end
                };
                if slot.is_some() {
                    return Err(refused());
                }
                *slot = Some(When::read(property).ok_or_else(refused)?);
                true
            }
            "DURATION" => {
                if self.duration.is_some() {
                    return Err(refused());
                }
                self.duration = Some(Duration::parse(property.value()).ok_or_else(refused)?);
                true
            }
            "UID" => fill(&mut self.uid, || Some(property.as_text())),
            "DTSTAMP" => fill(&mut self.stamp, || match When::read(property)? {
                When::Utc(moment) => Some(moment),
                _ => None,
            }),
            "SEQUENCE" => fill(&mut self.sequence, || property.value().parse().ok()),
            "SUMMARY" => fill(&mut self.summary, || Some(property.as_text())),
            "DESCRIPTION" => fill(&mut self.description, || Some(property.as_text())),
            "LOCATION" => fill(&mut self.location, || Some(property.as_text())),
            "URL" => fill(&mut self.url, || Some(property.value().to_owned())),
            "STATUS" => fill(&mut self.status, || {
                worded(&Status::ALL, Status::word, property.value())
            }),
            "TRANSP" => fill(&mut self.transparency, || {
                worded(&Transparency::ALL, Transparency::word, property.value())
            }),
            _ => false,
        };
        Ok(typed)
    }

    /// The component that writes it: its identity, its times and what it
    /// says first, in that order, then every other property and every
    /// component it holds.
    ///
    /// # Errors
    ///
    /// [`Kind::Year`] where a time is outside the years 0 to 9999.
    pub fn to_component(&self) -> Result<Component, Error> {
        let refused = || Error::whole(Kind::Year);
        let mut component = Component::new(EVENT);
        let mut add = |property: Option<Property>| {
            if let Some(property) = property {
                component.push_property(property);
            }
        };
        add(self.uid.as_deref().map(|uid| Property::text("UID", uid)));
        add(self
            .sequence
            .map(|sequence| Property::raw("SEQUENCE", &sequence.to_string())));
        if let Some(stamp) = self.stamp {
            add(Some(Property::raw(
                "DTSTAMP",
                &written_utc(stamp).ok_or_else(refused)?,
            )));
        }
        for (name, when) in [("DTSTART", &self.start), ("DTEND", &self.end)] {
            if let Some(when) = when {
                add(Some(when.property(name).ok_or_else(refused)?));
            }
        }
        add(self
            .duration
            .map(|duration| Property::raw("DURATION", &duration.to_string())));
        for (name, text) in [
            ("SUMMARY", &self.summary),
            ("DESCRIPTION", &self.description),
            ("LOCATION", &self.location),
        ] {
            add(text.as_deref().map(|text| Property::text(name, text)));
        }
        add(self.url.as_deref().map(|url| Property::raw("URL", url)));
        add(self
            .status
            .map(|status| Property::raw("STATUS", status.word())));
        add(self
            .transparency
            .map(|transparency| Property::raw("TRANSP", transparency.word())));
        for property in &self.extra {
            add(Some(property.clone()));
        }
        for held in &self.components {
            component.push_component(held.clone());
        }
        Ok(component)
    }

    /// Its identity, `UID`, unique in the world.
    #[must_use]
    pub fn uid(&self) -> Option<&str> {
        self.uid.as_deref()
    }

    /// The moment it was written, `DTSTAMP`, where it is one in UTC.
    #[must_use]
    pub const fn stamp(&self) -> Option<Timestamp> {
        self.stamp
    }

    /// Its version, `SEQUENCE`.
    #[must_use]
    pub const fn sequence(&self) -> Option<u32> {
        self.sequence
    }

    /// When it starts, `DTSTART`.
    #[must_use]
    pub const fn start(&self) -> Option<&When> {
        self.start.as_ref()
    }

    /// When it ends, `DTEND`, before which it lasts.
    #[must_use]
    pub const fn end(&self) -> Option<&When> {
        self.end.as_ref()
    }

    /// How long it lasts from its start, `DURATION`.
    #[must_use]
    pub const fn duration(&self) -> Option<Duration> {
        self.duration
    }

    /// Its title, `SUMMARY`.
    #[must_use]
    pub fn summary(&self) -> Option<&str> {
        self.summary.as_deref()
    }

    /// Its text, `DESCRIPTION`.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Its place, `LOCATION`.
    #[must_use]
    pub fn location(&self) -> Option<&str> {
        self.location.as_deref()
    }

    /// The page of what it stands for, `URL`.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Whether it is sure to happen, `STATUS`.
    #[must_use]
    pub const fn status(&self) -> Option<Status> {
        self.status
    }

    /// Whether it takes its time, `TRANSP`.
    #[must_use]
    pub const fn transparency(&self) -> Option<Transparency> {
        self.transparency
    }

    /// Every property it is not typed by, and every typed one that could
    /// not be read, as written, in order.
    #[must_use]
    pub fn extra(&self) -> &[Property] {
        &self.extra
    }

    /// The components it holds, such as its alarms, in order.
    #[must_use]
    pub fn components(&self) -> &[Component] {
        &self.components
    }

    /// The line its `BEGIN` was read from; `None` for one that was made.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        self.line
    }
}

/// Fills `slot` with what `read` answers, where it is empty and `read`
/// answers, and says whether it did.
fn fill<T>(slot: &mut Option<T>, read: impl FnOnce() -> Option<T>) -> bool {
    if slot.is_some() {
        return false;
    }
    *slot = read();
    slot.is_some()
}

/// Which of its parts it has and how many others, never what they say.
impl fmt::Debug for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Event")
            .field("start", &self.start.is_some())
            .field("end", &self.end.is_some())
            .field("duration", &self.duration.is_some())
            .field("extra", &self.extra.len())
            .field("components", &self.components.len())
            .field("line", &self.line)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
