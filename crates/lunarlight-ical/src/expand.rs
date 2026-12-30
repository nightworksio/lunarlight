//! The times a calendar's events happen within a window: each recurrence
//! expanded, its exceptions and overrides applied, within a bound of work.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};
use lunarlight_lines::Place;

use crate::days::{DAY, of_wall, to_wall};
use crate::error::{Error, Kind};
use crate::event::{Event, Range, Rdate};
use crate::rule::Rule;
use crate::tree::Component;
use crate::value::{Duration, When};
use crate::walk::{Budget, Ends, walk};
use crate::zone::{Zone, Zones};

/// The most occurrences one expansion answers; past them it is cut short.
///
/// Those answered are the earliest: an expansion holds no more than one
/// past this many at once, the latest let go as earlier ones are found, so
/// what it holds is bounded however many the file names.
pub const MOST_OCCURRENCES: usize = 10_000;

/// The most two offsets from UTC differ by, in seconds: each is within 26
/// hours of it, as `jiff` holds them.
const OFFSETS_APART: i64 = 187_198;

/// The stretch of time occurrences are asked for, from `from` up to but not
/// including `until`, and the zone a time with none is read in.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    from: Timestamp,
    until: Timestamp,
    floating: TimeZone,
}

impl Window {
    /// From `from` up to `until`, a day and a wall-clock time with no zone
    /// read in UTC.
    #[must_use]
    pub const fn new(from: Timestamp, until: Timestamp) -> Self {
        Self {
            from,
            until,
            floating: TimeZone::UTC,
        }
    }

    /// The same window, a day and a wall-clock time with no zone read in
    /// `zone`, as the person who reads the calendar lives by: a birthday
    /// is the day on their clock.
    #[must_use]
    pub fn floating(mut self, zone: TimeZone) -> Self {
        self.floating = zone;
        self
    }

    /// Where it starts.
    #[must_use]
    pub const fn from(&self) -> Timestamp {
        self.from
    }

    /// Where it ends, which is not in it.
    #[must_use]
    pub const fn until(&self) -> Timestamp {
        self.until
    }

    /// Whether something from `start` to `end` is in it at all: it starts
    /// before the window ends and ends after it starts, or, taking no
    /// time, is at the window's start or after.
    pub(crate) fn holds(&self, start: Timestamp, end: Timestamp) -> bool {
        start < self.until && (end > self.from || end == start && start >= self.from)
    }

    /// The same window starting `back` seconds earlier and ending `ahead`
    /// seconds later, each no further than the instants there are.
    pub(crate) fn widened(&self, back: i64, ahead: i64) -> Self {
        let moved = |at: Timestamp, by: i64| {
            let seconds = at
                .as_second()
                .saturating_add(by)
                .clamp(Timestamp::MIN.as_second(), Timestamp::MAX.as_second());
            Timestamp::from_second(seconds).unwrap_or(at)
        };
        Self {
            from: moved(self.from, back.saturating_neg()),
            until: moved(self.until, ahead),
            floating: self.floating.clone(),
        }
    }
}

/// A time an event happens: when it starts and ends, in the form of the
/// event's start, and which time of its recurrence it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Occurrence {
    event: Arc<Event>,
    start: When,
    end: When,
    starts: Timestamp,
    ends: Timestamp,
    recurrence_id: Option<When>,
    zone: Zone,
}

impl Occurrence {
    /// The event it is of: the recurring one, or the override that
    /// replaces this time of it.
    #[must_use]
    pub fn event(&self) -> &Event {
        &self.event
    }

    /// When it starts, in the form of its event's start, and on its zone's
    /// clock as it is: a time the clocks skip is read by on by the gap.
    #[must_use]
    pub const fn start(&self) -> &When {
        &self.start
    }

    /// When it ends, in the same form, before which it lasts.
    #[must_use]
    pub const fn end(&self) -> &When {
        &self.end
    }

    /// The instant it starts.
    #[must_use]
    pub const fn starts(&self) -> Timestamp {
        self.starts
    }

    /// The instant it ends.
    #[must_use]
    pub const fn ends(&self) -> Timestamp {
        self.ends
    }

    /// Which time of a recurring event it is, as a `RECURRENCE-ID` names
    /// it; nothing for an event that does not recur.
    #[must_use]
    pub const fn recurrence_id(&self) -> Option<&When> {
        self.recurrence_id.as_ref()
    }

    /// The event it is of, shared.
    pub(crate) const fn shared(&self) -> &Arc<Event> {
        &self.event
    }

    /// The zone its times are read in, whose clock a length of days is
    /// counted on.
    pub(crate) const fn zone(&self) -> &Zone {
        &self.zone
    }
}

/// The occurrences of a calendar's events within a window, in the order
/// they start, and whether a bound of work cut the answer short.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Expansion {
    occurrences: Vec<Occurrence>,
    cut_short: bool,
    /// How many occurrences in the window were found, answered or not:
    /// the work of the expansion, which the tests bound.
    #[cfg(test)]
    pub(crate) found: u64,
}

impl Expansion {
    /// Every occurrence, in the order they start, those that start at once
    /// in the order of their events in the file.
    #[must_use]
    pub fn occurrences(&self) -> &[Occurrence] {
        &self.occurrences
    }

    /// Whether a bound of work stopped the expansion before the window's
    /// end: a recurrence walked through a 400-year cycle of the calendar,
    /// or one that named 10,000 times, the walks of all of them together
    /// spent the work one expansion may do, or more than
    /// [`MOST_OCCURRENCES`] were found. What is answered is right as far
    /// as it goes.
    #[must_use]
    pub const fn cut_short(&self) -> bool {
        self.cut_short
    }
}

/// An override of a time and every later one: the time it replaces, how
/// far it moves the later ones in seconds, how long they last, the frame
/// they are written in, and the override.
type Future = (Timestamp, i64, Length, Frame, Arc<Event>);

/// An override of a recurring event: its component, the event it is, and
/// its `RECURRENCE-ID`, the time it replaces, and which times from there.
type Override<'a> = (&'a Component, &'a Arc<Event>, &'a When, Range);

/// How long each time of an event lasts.
#[derive(Debug, Clone, Copy)]
enum Length {
    /// Days on the wall clock, then seconds: a `DURATION`, or the days
    /// from a day's start to its end.
    Nominal { days: i64, seconds: i64 },
    /// Seconds: from a time's start to its end.
    Exact(i64),
}

impl Length {
    /// How many seconds it may take, at the most. A length of days ends on
    /// the wall clock that many days on, which the clocks may have moved
    /// by as much as two offsets differ.
    fn longest(self) -> i64 {
        match self {
            Self::Nominal { days: 0, seconds } | Self::Exact(seconds) => seconds,
            Self::Nominal { days, seconds } => days
                .saturating_mul(DAY)
                .saturating_add(seconds)
                .saturating_add(OFFSETS_APART),
        }
    }
}

/// The zone a time is read by, and the form it is written in.
#[derive(Clone)]
struct Frame {
    zone: Zone,
    /// The name of a zone a `TZID` names, for a time written in one.
    name: Option<String>,
    /// Whether its times are days, written as dates.
    date: bool,
    /// Whether its times are moments in UTC.
    utc: bool,
}

impl Frame {
    /// `at` as this frame writes a time.
    fn form(&self, at: Timestamp) -> Option<When> {
        if self.utc {
            return Some(When::Utc(at));
        }
        let wall = self.zone.wall(at)?;
        Some(match (&self.name, self.date) {
            (_, true) => When::Date(wall.date()),
            (Some(zone), false) => When::Zoned {
                wall,
                zone: zone.clone(),
            },
            (None, false) => When::Floating(wall),
        })
    }
}

/// An expansion under way.
struct Expanding<'a> {
    window: &'a Window,
    zones: Zones<'a>,
    floating: Zone,
    /// The earliest occurrences found, at most one past the most answered,
    /// by the instant each starts and then the order it was found in, which
    /// is the order of those that start at once.
    kept: BTreeMap<(Timestamp, u64), Occurrence>,
    /// How many occurrences in the window were found, held or not.
    found: u64,
    /// What the walks of the expansion, its zones' among them, may still do.
    budget: Budget,
    cut_short: bool,
}

/// The occurrences of the events `calendar` holds within `window`, each
/// `TZID` read as the calendar defines it or as `lookup` answers.
pub(crate) fn expand(
    calendar: &Component,
    window: &Window,
    lookup: &dyn Fn(&str) -> Option<TimeZone>,
) -> Result<Expansion, Error> {
    let mut events = Vec::new();
    for component in calendar.components() {
        if component.name() == crate::event::EVENT {
            events.push((component, Arc::new(Event::read(component)?)));
        }
    }
    // Each override, by the `UID` it shares with its event, in the order of
    // the file, and each `UID` of an event that is none, so that each is
    // found by a search and not by a pass over every event. An event with
    // no `UID` shares it with none: it overrides nothing and nothing
    // overrides it.
    let mut overrides_of: BTreeMap<&str, Vec<Override<'_>>> = BTreeMap::new();
    let mut masters = BTreeSet::new();
    for (component, event) in &events {
        let Some(uid) = event.uid() else {
            continue;
        };
        match event.recurrence_id() {
            Some((id, range)) => overrides_of
                .entry(uid)
                .or_default()
                .push((*component, event, id, range)),
            None => {
                masters.insert(uid);
            }
        }
    }
    let utc_day = |at: Timestamp| at.as_second().div_euclid(DAY);
    let earliest = events
        .iter()
        .filter_map(|(_, event)| {
            event
                .start()
                .map(|start| of_wall(start.wall()).div_euclid(DAY))
        })
        .min()
        .unwrap_or_else(|| utc_day(window.from))
        .min(utc_day(window.from))
        .saturating_sub(2);
    let mut expanding = Expanding {
        window,
        zones: Zones::new(
            calendar,
            lookup,
            earliest,
            utc_day(window.until).saturating_add(3),
        ),
        floating: Zone::Database(window.floating.clone()),
        kept: BTreeMap::new(),
        found: 0,
        budget: Budget::new(),
        cut_short: false,
    };
    for (component, event) in &events {
        if let Some((id, _)) = event.recurrence_id() {
            // An override is answered with the event it overrides, or on
            // its own where the file has no such event.
            if !event.uid().is_some_and(|uid| masters.contains(uid)) {
                expanding.single(component, event, event.start().unwrap_or(id), None)?;
            }
            continue;
        }
        // The event itself, which has no `RECURRENCE-ID`, is none of its
        // overrides. They are answered once, with the first event of their
        // `UID`, so that a file of many events of one `UID` costs each
        // override once and answers none twice.
        let overrides = event
            .uid()
            .and_then(|uid| overrides_of.remove(uid))
            .unwrap_or_default();
        expanding.recurring(component, event, &overrides)?;
    }
    #[cfg(test)]
    let found = expanding.found;
    let Expanding {
        kept,
        mut cut_short,
        zones,
        ..
    } = expanding;
    let mut occurrences: Vec<Occurrence> = kept.into_values().collect();
    if occurrences.len() > MOST_OCCURRENCES {
        occurrences.truncate(MOST_OCCURRENCES);
        cut_short = true;
    }
    Ok(Expansion {
        occurrences,
        cut_short: cut_short || zones.cut_short,
        #[cfg(test)]
        found,
    })
}

/// Where the first property of `component` whose `TZID` is `name` is.
fn place_of(component: &Component, name: &str) -> Option<Place> {
    component
        .properties()
        .iter()
        .find(|property| {
            property
                .find_param("TZID")
                .is_some_and(|zone| zone.value() == name)
        })
        .and_then(crate::tree::Property::place)
}

impl Expanding<'_> {
    /// The frame `start` is read in.
    fn frame(&mut self, component: &Component, start: &When) -> Result<Frame, Error> {
        let (zone, name) = match start {
            When::Zoned { zone, .. } => (self.zone(component, zone)?, Some(zone.clone())),
            When::Utc(_) => (Zone::Database(TimeZone::UTC), None),
            When::Date(_) | When::Floating(_) => (self.floating.clone(), None),
        };
        Ok(Frame {
            zone,
            name,
            date: start.is_date(),
            utc: matches!(start, When::Utc(_)),
        })
    }

    /// The zone `name` names.
    fn zone(&mut self, component: &Component, name: &str) -> Result<Zone, Error> {
        self.zones
            .get(name, &mut self.budget)?
            .cloned()
            .ok_or_else(|| Error::at(Kind::Zone, place_of(component, name)))
    }

    /// The instant `when` stands for, a time with no zone read by `frame`.
    fn place(
        &mut self,
        component: &Component,
        when: &When,
        frame: &Frame,
    ) -> Result<Option<Timestamp>, Error> {
        Ok(match when {
            When::Utc(moment) => Some(*moment),
            When::Zoned { wall, zone } => self.zone(component, zone)?.instant(*wall),
            When::Date(_) | When::Floating(_) => frame.zone.instant(when.wall()),
        })
    }

    /// How long each time of `event` lasts, never less than nothing.
    fn length(
        &mut self,
        component: &Component,
        event: &Event,
        frame: &Frame,
    ) -> Result<Length, Error> {
        let Some(start) = event.start() else {
            return Ok(Length::Exact(0));
        };
        let length = match (event.end(), event.duration()) {
            (Some(end), _) if start.is_date() => Length::Nominal {
                days: of_wall(end.wall())
                    .saturating_sub(of_wall(start.wall()))
                    .div_euclid(DAY),
                seconds: 0,
            },
            (Some(end), _) => {
                let starts = self.place(component, start, frame)?;
                let ends = self.place(component, end, frame)?;
                match (starts, ends) {
                    (Some(starts), Some(ends)) => {
                        Length::Exact(ends.as_second().saturating_sub(starts.as_second()))
                    }
                    _ => Length::Exact(0),
                }
            }
            (None, Some(duration)) => nominal(duration),
            (None, None) if start.is_date() => Length::Nominal {
                days: 1,
                seconds: 0,
            },
            (None, None) => Length::Exact(0),
        };
        Ok(match length {
            Length::Nominal { days, seconds } => Length::Nominal {
                days: days.max(0),
                seconds: seconds.max(0),
            },
            Length::Exact(seconds) => Length::Exact(seconds.max(0)),
        })
    }

    /// The occurrence of `event` that starts at `starts`, lasting `length`
    /// in `frame`, and is the time `recurrence_id` of its recurrence.
    fn occurrence(
        event: &Arc<Event>,
        frame: &Frame,
        starts: Timestamp,
        length: Length,
        recurrence_id: Option<When>,
    ) -> Option<Occurrence> {
        let ends = match length {
            Length::Exact(seconds) => starts.checked_add(seconds.seconds()).ok()?,
            Length::Nominal { days, seconds } => {
                let wall = frame.zone.wall(starts)?;
                let later = to_wall(of_wall(wall).saturating_add(days.saturating_mul(DAY)))?;
                frame
                    .zone
                    .instant(later)?
                    .checked_add(seconds.seconds())
                    .ok()?
            }
        };
        Some(Occurrence {
            event: Arc::clone(event),
            start: frame.form(starts)?,
            end: frame.form(ends)?,
            starts,
            ends,
            recurrence_id,
            zone: frame.zone.clone(),
        })
    }

    /// Answers `occurrence` where it is in the window and among the
    /// earliest found: the latest held is let go for it once one past the
    /// most answered are held.
    fn keep(&mut self, occurrence: Occurrence) {
        if !self.window.holds(occurrence.starts, occurrence.ends) {
            return;
        }
        self.kept
            .insert((occurrence.starts, self.found), occurrence);
        self.found = self.found.saturating_add(1);
        if self.kept.len() > MOST_OCCURRENCES.saturating_add(1) {
            self.kept.pop_last();
        }
    }

    /// The instant the latest occurrence held starts at, once one past the
    /// most answered are held: one found later is not answered, so no walk
    /// need go past it.
    fn latest_held(&self) -> Option<Timestamp> {
        if self.kept.len() > MOST_OCCURRENCES {
            self.kept.last_key_value().map(|((starts, _), _)| *starts)
        } else {
            None
        }
    }

    /// The one time of an event that does not recur, or of an override,
    /// from `start`: its `DTSTART`, or an override's `RECURRENCE-ID` where
    /// it has none.
    fn single(
        &mut self,
        component: &Component,
        event: &Arc<Event>,
        start: &When,
        master: Option<&Frame>,
    ) -> Result<(), Error> {
        let recurrence_id = event.recurrence_id().map(|(when, _)| when.clone());
        let frame = self.frame(component, start)?;
        let length = self.length(component, event, &frame)?;
        let read_by = master.unwrap_or(&frame);
        let Some(starts) = self.place(component, start, read_by)? else {
            return Ok(());
        };
        let id = match &recurrence_id {
            Some(id) => self
                .place(component, id, read_by)?
                .and_then(|at| read_by.form(at)),
            None => None,
        };
        // A time whose end is past the last instant is none.
        if let Some(occurrence) = Self::occurrence(event, &frame, starts, length, id) {
            self.keep(occurrence);
        }
        Ok(())
    }

    /// Every time of `event` in the window: its start, the times its rules
    /// and `RDATE`s name, less its `EXDATE`s, each replaced where one of
    /// `overrides` names it.
    fn recurring(
        &mut self,
        component: &Component,
        event: &Arc<Event>,
        overrides: &[Override<'_>],
    ) -> Result<(), Error> {
        let Some(start) = event.start() else {
            return Ok(());
        };
        if event.rules().is_empty() && event.rdates().is_empty() {
            for (component, each, id, _) in overrides {
                self.single(component, each, each.start().unwrap_or(id), None)?;
            }
            return self.single(component, event, start, None);
        }
        let frame = self.frame(component, start)?;
        let length = self.length(component, event, &frame)?;
        let (replaced, mut futures) = self.overrides(overrides, &frame)?;
        futures.sort_by_key(|(at, ..)| *at);
        let longest = futures
            .iter()
            .map(|(_, _, length, ..)| length.longest())
            .fold(length.longest(), i64::max);
        let later = futures
            .iter()
            .map(|(_, by, ..)| *by)
            .max()
            .unwrap_or(0)
            .max(0);
        let earlier = futures
            .iter()
            .map(|(_, by, ..)| *by)
            .min()
            .unwrap_or(0)
            .min(0);
        // A time matters where it starts before the window ends and ends
        // after it starts: it starts at an instant from the window's start
        // less the longest a time lasts and the furthest an override moves
        // one later, to the last whole second before the window's end less
        // the furthest one moves one earlier. Where one past the most
        // answered are held already, one that starts after the latest of
        // them is not answered, so it ends there instead. On the wall clock
        // it is walked on, that is from the earliest with the least offset
        // near it to the latest with the greatest.
        let earliest = self
            .window
            .from
            .as_second()
            .saturating_sub(longest)
            .saturating_sub(later);
        let before_end = second_before(self.window.until);
        let latest = self
            .latest_held()
            .map_or(before_end, |held| before_end.min(held.as_second()))
            .saturating_sub(earlier);
        let from = earliest.saturating_add(frame.zone.offsets(earliest).0);
        let last = latest.saturating_add(frame.zone.offsets(latest).1);
        // The times, as the instants they start at, with their walls.
        let mut times: Vec<(Timestamp, Option<Length>)> = Vec::new();
        if let Some(at) = self.place(component, start, &frame)? {
            times.push((at, None));
        }
        let start_wall = start.wall();
        for rule in event.rules() {
            let walked = self.walk(component, rule, start_wall, &frame, from, last)?;
            self.cut_short |= walked.1;
            for wall in walked.0 {
                if let Some(at) = frame.zone.instant(wall) {
                    times.push((at, None));
                }
            }
        }
        self.rdates(component, event, &frame, &mut times)?;
        let Some(mut excluded) = self.excluded(component, event, &frame)? else {
            return Ok(());
        };
        // A file may name a million `EXDATE`s and as many times, so each
        // time is looked up in them by a search.
        excluded.sort_unstable();
        times.sort_by_key(|(at, _)| *at);
        times.dedup_by_key(|(at, _)| *at);
        for (at, own) in times {
            if excluded.binary_search(&at).is_ok() || replaced.binary_search(&at).is_ok() {
                continue;
            }
            // The last override of this and the future at or before the
            // time moves it, and the time it names is answered by the
            // override itself.
            let latest = futures
                .partition_point(|(from, ..)| *from <= at)
                .checked_sub(1)
                .and_then(|last| futures.get(last));
            if latest.is_some_and(|(from, ..)| *from == at) {
                continue;
            }
            let id = frame.form(at);
            let occurrence = match latest {
                Some((_, by, own_length, own_frame, each)) => {
                    let Ok(moved_to) = at.checked_add(by.seconds()) else {
                        continue;
                    };
                    Self::occurrence(each, own_frame, moved_to, *own_length, id)
                }
                None => Self::occurrence(event, &frame, at, own.unwrap_or(length), id),
            };
            if let Some(occurrence) = occurrence {
                self.keep(occurrence);
            }
        }
        Ok(())
    }

    /// Adds to `times` each time an `RDATE` of `event` names, read by
    /// `frame`, with its own length where it is a period.
    fn rdates(
        &mut self,
        component: &Component,
        event: &Event,
        frame: &Frame,
        times: &mut Vec<(Timestamp, Option<Length>)>,
    ) -> Result<(), Error> {
        for rdate in event.rdates() {
            // Each is a time named, as a rule's are: past what the
            // expansion may name, the rest are not.
            if !self.budget.names() {
                self.cut_short = true;
                break;
            }
            let Some(at) = self.place(component, rdate.start(), frame)? else {
                continue;
            };
            let own = match rdate {
                Rdate::At(_) => None,
                // A period has its end or its length, and never both.
                Rdate::During(period) => match period.end() {
                    Some(end) => self.place(component, end, frame)?.map(|end| {
                        Length::Exact(end.as_second().saturating_sub(at.as_second()).max(0))
                    }),
                    None => period.duration().map(nominal),
                },
            };
            times.push((at, own));
        }
        Ok(())
    }

    /// The instants the `EXDATE`s of `event` start at, read by `frame`, or
    /// none where the expansion has spent its steps before it has them all.
    fn excluded(
        &mut self,
        component: &Component,
        event: &Event,
        frame: &Frame,
    ) -> Result<Option<Vec<Timestamp>>, Error> {
        let mut excluded = Vec::new();
        for exdate in event.exdates() {
            // Each is a step. Past what the expansion may take, a time it
            // excludes would be answered, so none of this recurrence is.
            if !self.budget.takes(1) {
                self.cut_short = true;
                return Ok(None);
            }
            if let Some(at) = self.place(component, exdate, frame)? {
                excluded.push(at);
            }
        }
        Ok(Some(excluded))
    }

    /// Answers each of `overrides`, and says which times of the recurrence
    /// read by `frame` those of one time replace, by the instants those
    /// start at, sorted, and for those of this and the future, which
    /// replace theirs and the later ones, the instant they start from, how
    /// far they move the later times, for how long, in which frame and as
    /// which event.
    fn overrides(
        &mut self,
        overrides: &[Override<'_>],
        frame: &Frame,
    ) -> Result<(Vec<Timestamp>, Vec<Future>), Error> {
        let mut replaced = Vec::new();
        let mut futures = Vec::new();
        for &(component, each, id, range) in overrides {
            let Some(at) = self.place(component, id, frame)? else {
                continue;
            };
            let start = each.start().unwrap_or(id);
            if range == Range::ThisAndFuture {
                let own = self.frame(component, start)?;
                let starts = self.place(component, start, &own)?;
                let by = starts.map_or(0, |starts| {
                    starts.as_second().saturating_sub(at.as_second())
                });
                let length = self.length(component, each, &own)?;
                futures.push((at, by, length, own, Arc::clone(each)));
            } else {
                replaced.push(at);
            }
            self.single(component, each, start, Some(frame))?;
        }
        replaced.sort_unstable();
        Ok((replaced, futures))
    }

    /// The wall clocks `rule` names from `start`, those from `from` to
    /// `last` as seconds from 1970 on the wall clock, and whether its walk
    /// was cut short.
    fn walk(
        &mut self,
        component: &Component,
        rule: &Rule,
        start: DateTime,
        frame: &Frame,
        from: i64,
        last: i64,
    ) -> Result<(Vec<DateTime>, bool), Error> {
        let until = match rule.until() {
            Some(until @ When::Utc(_)) => self.place(component, until, frame)?,
            _ => None,
        };
        let until_wall = rule.until().map(When::wall);
        let date_until = rule.until().is_some_and(When::is_date);
        let past_until = |wall: DateTime| match (until, until_wall) {
            (Some(until), _) => frame.zone.instant(wall).is_some_and(|at| at > until),
            (None, Some(until)) if date_until => wall.date() > until.date(),
            (None, Some(until)) => wall > until,
            (None, None) => false,
        };
        let ends = Ends {
            from: Some(from),
            last,
            past_until: &past_until,
        };
        let walked = walk(rule, start, &ends, &mut self.budget);
        Ok((walked.times, walked.cut_short))
    }
}

/// The last whole second before `at`, as seconds from 1970.
fn second_before(at: Timestamp) -> i64 {
    let whole = at.as_second();
    if Timestamp::from_second(whole).is_ok_and(|second| second < at) {
        whole
    } else {
        whole.saturating_sub(1)
    }
}

/// A `DURATION` as days on the wall clock and seconds, either way.
fn nominal(duration: Duration) -> Length {
    let sign = if duration.negative() { -1 } else { 1 };
    Length::Nominal {
        days: i64::from(duration.days()).saturating_mul(sign),
        seconds: i64::from(duration.seconds()).saturating_mul(sign),
    }
}

#[cfg(test)]
mod tests;
