//! A `VFREEBUSY`: the stretches someone is busy or free in, as one calendar
//! answers another that asks when to meet, read and written.

use std::fmt;

use jiff::Timestamp;

use crate::busy::{BusyPeriod, BusyType, merged};
use crate::days::DAY;
use crate::error::{Error, Kind};
use crate::event::fill;
use crate::tree::{Component, Property};
use crate::value::{Period, When, written_utc};
use crate::write::listed;

/// The name of a free/busy component.
pub(crate) const FREE_BUSY: &str = "VFREEBUSY";

/// A free/busy answer: whose and when, the stretch it covers, and each
/// stretch in it that is busy or free.
///
/// Its times are moments in UTC, as RFC 5545 asks of every one in it, and
/// one that is not is refused rather than read in a zone guessed for it.
/// Its stretches are held as one list without overlaps, sorted, as
/// [`periods`](Self::periods) says, so a file that writes one stretch on
/// several lines reads as the same answer as one that writes it once.
/// Every other property, `ORGANIZER` and `ATTENDEE` among them, is kept in
/// [`extra`](Self::extra) as it is written.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct FreeBusy {
    uid: Option<String>,
    stamp: Option<Timestamp>,
    start: Option<Timestamp>,
    end: Option<Timestamp>,
    periods: Vec<BusyPeriod>,
    extra: Vec<Property>,
    components: Vec<Component>,
    line: Option<usize>,
}

impl FreeBusy {
    /// An answer to be written: `uid`, unique in the world, and `stamp`, the
    /// moment it is written, its `DTSTAMP`.
    #[must_use]
    pub fn new(uid: &str, stamp: Timestamp) -> Self {
        Self {
            uid: Some(uid.to_owned()),
            stamp: Some(stamp),
            start: None,
            end: None,
            periods: Vec::new(),
            extra: Vec::new(),
            components: Vec::new(),
            line: None,
        }
    }

    /// The same answer, covering the stretch from `start`, its `DTSTART`.
    #[must_use]
    pub const fn with_start(mut self, start: Timestamp) -> Self {
        self.start = Some(start);
        self
    }

    /// The same answer, covering the stretch up to `end`, its `DTEND`.
    #[must_use]
    pub const fn with_end(mut self, end: Timestamp) -> Self {
        self.end = Some(end);
        self
    }

    /// The same answer with `period` among its stretches, merged with one
    /// of its type it overlaps or touches, and left out where it takes no
    /// time.
    #[must_use]
    pub fn with_period(mut self, period: BusyPeriod) -> Self {
        self.periods.push(period);
        self.periods = merged(self.periods);
        self
    }

    /// The same answer with `property` after its other properties, such as
    /// its `ORGANIZER`.
    #[must_use]
    pub fn with_property(mut self, property: Property) -> Self {
        self.extra.push(property);
        self
    }

    /// The same answer holding `component`.
    #[must_use]
    pub fn with_component(mut self, component: Component) -> Self {
        self.components.push(component);
        self
    }

    /// The answer `component` holds, which is a `VFREEBUSY`.
    ///
    /// # Errors
    ///
    /// [`Kind::Value`] where a `DTSTART` or a `DTEND` is given twice or is
    /// not a moment in UTC, and where a `FREEBUSY` holds a value that is not
    /// a period of moments in UTC, or one that ends before it starts, each
    /// on the line of the property.
    pub fn read(component: &Component) -> Result<Self, Error> {
        let mut answer = Self {
            line: component.line(),
            components: component.components().to_vec(),
            ..Self::default()
        };
        let mut periods = Vec::new();
        for property in component.properties() {
            let refused = || Error::at(Kind::Value, property.place());
            match property.name() {
                "DTSTART" | "DTEND" => {
                    let slot = if property.name() == "DTSTART" {
                        &mut answer.start
                    } else {
                        &mut answer.end
                    };
                    if slot.is_some() {
                        return Err(refused());
                    }
                    let Some(When::Utc(at)) = When::read(property) else {
                        return Err(refused());
                    };
                    *slot = Some(at);
                }
                "FREEBUSY" => {
                    let kind = property
                        .find_param("FBTYPE")
                        .map_or(BusyType::Busy, |kind| BusyType::from_word(kind.value()));
                    for value in property.value().split(',') {
                        periods.push(period(kind, value).ok_or_else(refused)?);
                    }
                }
                "UID" if fill(&mut answer.uid, || Some(property.as_text())) => {}
                "DTSTAMP"
                    if fill(&mut answer.stamp, || match When::read(property)? {
                        When::Utc(moment) => Some(moment),
                        _ => None,
                    }) => {}
                _ => answer.extra.push(property.clone()),
            }
        }
        answer.periods = merged(periods);
        Ok(answer)
    }

    /// The component that writes it: `UID`, `DTSTAMP`, `DTSTART` and
    /// `DTEND` first, then the `FREEBUSY` of each type of stretch it has, in
    /// the order of [`BusyType::ALL`], then every other property and every
    /// component it holds. A type's stretches are written at most
    /// [`MOST_VALUES_OF_A_PROPERTY`](crate::MOST_VALUES_OF_A_PROPERTY) to a
    /// `FREEBUSY`, so that no line passes the one a reader reads.
    ///
    /// # Errors
    ///
    /// [`Kind::Year`] where a time is outside the years 0 to 9999.
    pub fn to_component(&self) -> Result<Component, Error> {
        let year = || Error::whole(Kind::Year);
        let moment = |at: Timestamp| written_utc(at).ok_or_else(year);
        let mut component = Component::new(FREE_BUSY);
        if let Some(uid) = &self.uid {
            component = component.with_property(Property::text("UID", uid));
        }
        for (name, at) in [
            ("DTSTAMP", self.stamp),
            ("DTSTART", self.start),
            ("DTEND", self.end),
        ] {
            if let Some(at) = at {
                component = component.with_property(Property::raw(name, &moment(at)?));
            }
        }
        for kind in BusyType::ALL {
            let mut written = Vec::new();
            for period in self.periods.iter().filter(|period| period.kind() == kind) {
                written.push(format!(
                    "{}/{}",
                    moment(period.from())?,
                    moment(period.until())?
                ));
            }
            for list in listed(&written) {
                component = component.with_property(
                    Property::raw("FREEBUSY", &list).with_param("FBTYPE", [kind.word()]),
                );
            }
        }
        for property in &self.extra {
            component = component.with_property(property.clone());
        }
        for held in &self.components {
            component = component.with_component(held.clone());
        }
        Ok(component)
    }

    /// Its identity, `UID`.
    #[must_use]
    pub fn uid(&self) -> Option<&str> {
        self.uid.as_deref()
    }

    /// The moment it was written, `DTSTAMP`, where it is one in UTC.
    #[must_use]
    pub const fn stamp(&self) -> Option<Timestamp> {
        self.stamp
    }

    /// Where the stretch it covers starts, `DTSTART`.
    #[must_use]
    pub const fn start(&self) -> Option<Timestamp> {
        self.start
    }

    /// Where the stretch it covers ends, `DTEND`.
    #[must_use]
    pub const fn end(&self) -> Option<Timestamp> {
        self.end
    }

    /// Its stretches, `FREEBUSY`, in the order they start, those that start
    /// at once in the order of [`BusyType::ALL`]: of each type, those that
    /// overlap or touch merged into one, and none that takes no time.
    #[must_use]
    pub fn periods(&self) -> &[BusyPeriod] {
        &self.periods
    }

    /// Every property it is not typed by, as written, in order.
    #[must_use]
    pub fn extra(&self) -> &[Property] {
        &self.extra
    }

    /// The components it holds, in order.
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

/// The stretch of type `kind` a `FREEBUSY` value writes: `start/end` or
/// `start/duration`, each a moment in UTC; nothing where it is not one, or
/// where it ends before it starts.
fn period(kind: BusyType, value: &str) -> Option<BusyPeriod> {
    let period = Period::read(value, None)?;
    let When::Utc(from) = period.start() else {
        return None;
    };
    let until = match (period.end(), period.duration()) {
        (Some(When::Utc(end)), _) => *end,
        // A day is 24 hours in UTC, whose clock never changes.
        // The longest length is far short of the seconds an `i64` holds,
        // and a sum past the last instant is no instant.
        (None, Some(duration)) => Timestamp::from_second(
            from.as_second().saturating_add(
                i64::from(duration.days())
                    .saturating_mul(DAY)
                    .saturating_add(i64::from(duration.seconds())),
            ),
        )
        .ok()?,
        _ => return None,
    };
    (until >= *from).then_some(BusyPeriod::new(kind, *from, until))
}

/// Which of its parts it has and how many others, never who it is about.
impl fmt::Debug for FreeBusy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FreeBusy")
            .field("start", &self.start)
            .field("end", &self.end)
            .field("periods", &self.periods.len())
            .field("extra", &self.extra.len())
            .field("components", &self.components.len())
            .field("line", &self.line)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
