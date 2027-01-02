//! A `VALARM`: a reminder an event holds, read into its parts and written
//! from them, and the instants it fires at within a window.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::days::{DAY, of_wall, to_wall};
use crate::error::{Error, Kind};
use crate::event::{Event, Status, fill};
use crate::expand::{Held, Occurrence, Window, expand_held, whole};
use crate::tree::{Component, Param, Property};
use crate::value::{Duration, When, number, written_utc};
use crate::zone::Zone;

/// The name of an alarm's component.
pub(crate) const ALARM: &str = "VALARM";

/// The most firings one answer lists, the earliest; past them it is cut
/// short.
pub const MOST_FIRINGS: usize = 10_000;

/// The most instants one answer works out for its alarms, in the window or
/// not, before it is cut short: each alarm of each time of its events, and
/// each repeat of one looked at.
///
/// The times expanded are bounded, but each may have as many alarms as the
/// file has components, and those that fire outside the window are worked
/// out all the same: ten thousand times of fifty thousand alarms would be
/// half a billion. A calendar's few alarms to each of its times are a few
/// tens of thousands at the most.
pub const MOST_FIRINGS_TRIED: usize = 1_000_000;

/// Three days, in seconds: past the most two offsets of a zone can differ
/// by, so that a length of days counted on a zone's clock is never further
/// from the same length in seconds.
const SLACK: i64 = 259_200;

/// What an alarm does when it fires, as `ACTION` says.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Action {
    /// `AUDIO`: it plays a sound.
    Audio,
    /// `DISPLAY`: it shows its `DESCRIPTION`.
    Display,
    /// `EMAIL`: it sends its `SUMMARY` and `DESCRIPTION` to its attendees.
    Email,
    /// Any other word, in upper case: one program's `X-` action, or one RFC
    /// 5545 retired, such as `PROCEDURE`.
    Other(String),
}

impl Action {
    /// The action `word` names, in any case.
    #[must_use]
    pub fn from_word(word: &str) -> Self {
        let word = word.to_ascii_uppercase();
        match word.as_str() {
            "AUDIO" => Self::Audio,
            "DISPLAY" => Self::Display,
            "EMAIL" => Self::Email,
            _ => Self::Other(word),
        }
    }

    /// The word RFC 5545 writes it as, in upper case.
    #[must_use]
    pub fn word(&self) -> &str {
        match self {
            Self::Audio => "AUDIO",
            Self::Display => "DISPLAY",
            Self::Email => "EMAIL",
            Self::Other(word) => word,
        }
    }
}

/// Which of the three it is, never what another word says.
impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Audio => "Audio",
            Self::Display => "Display",
            Self::Email => "Email",
            Self::Other(_) => "Other(..)",
        })
    }
}

/// Which end of its event's time an alarm is set from, as `RELATED` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Related {
    /// `START`, which it is unless it says otherwise.
    Start,
    /// `END`.
    End,
}

/// When an alarm fires, as `TRIGGER` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trigger {
    /// A length before or after its event's start or end, the start of each
    /// time a recurring event happens: `TRIGGER:-PT15M`. Its days are days
    /// on the clock the event's times are read by, as an event's own length
    /// is, so an alarm a day before nine is at nine across a change of the
    /// clocks.
    Relative {
        /// How long before (a negative length) or after it fires.
        offset: Duration,
        /// Whether it is set from the start or the end.
        related: Related,
    },
    /// A moment, the same for every time the event happens, which RFC 5545
    /// writes in UTC: `TRIGGER;VALUE=DATE-TIME:20261224T080000Z`.
    At(Timestamp),
}

impl Trigger {
    /// The trigger `property` holds: a length, or with `VALUE=DATE-TIME` a
    /// moment in UTC; nothing where it is neither, or where its `RELATED`
    /// is not `START` or `END`.
    fn read(property: &Property) -> Option<Self> {
        let related = match property.find_param("RELATED").map(Param::value) {
            None => Related::Start,
            Some(word) if word.eq_ignore_ascii_case("START") => Related::Start,
            Some(word) if word.eq_ignore_ascii_case("END") => Related::End,
            Some(_) => return None,
        };
        let relative =
            || Duration::parse(property.value()).map(|offset| Self::Relative { offset, related });
        match property.find_param("VALUE").map(Param::value) {
            None => relative(),
            Some(kind) if kind.eq_ignore_ascii_case("DURATION") => relative(),
            // Every other kind but `DATE` the value's reader refuses, and a
            // day is no moment in UTC, so `DATE-TIME` is the one read here.
            Some(kind) => match When::read_value(property.value(), Some(kind), None)? {
                When::Utc(at) => Some(Self::At(at)),
                _ => None,
            },
        }
    }

    /// The `TRIGGER` that writes it, or nothing where its moment is outside
    /// the years 0 to 9999.
    fn property(&self) -> Option<Property> {
        Some(match self {
            Self::Relative {
                offset,
                related: Related::Start,
            } => Property::raw("TRIGGER", &offset.to_string()),
            Self::Relative {
                offset,
                related: Related::End,
            } => Property::raw("TRIGGER", &offset.to_string()).with_param("RELATED", ["END"]),
            Self::At(at) => {
                Property::raw("TRIGGER", &written_utc(*at)?).with_param("VALUE", ["DATE-TIME"])
            }
        })
    }
}

/// An alarm: what it does, when it fires, how often it fires again, what
/// it says, and everything else it holds.
///
/// It is read strictly where it says when it fires, as a reminder at a
/// guessed time is one too early or too late: an `ACTION` and a `TRIGGER`
/// it must have, once each, a `TRIGGER` that cannot be read, a `REPEAT`
/// that is not a count, and a `DURATION` that is not a length forward are
/// refused, and so is a `REPEAT` without a `DURATION` or the reverse, as
/// RFC 5545 asks them together. Every other property is kept in
/// [`extra`](Self::extra) as it is written, a second `SUMMARY` or
/// `DESCRIPTION` among them.
#[derive(Clone, PartialEq, Eq)]
pub struct Alarm {
    action: Action,
    trigger: Trigger,
    repeat: Option<(u32, Duration)>,
    summary: Option<String>,
    description: Option<String>,
    extra: Vec<Property>,
    components: Vec<Component>,
    line: Option<usize>,
}

impl Alarm {
    /// An alarm that does `action` when `trigger` says.
    #[must_use]
    pub const fn new(action: Action, trigger: Trigger) -> Self {
        Self {
            action,
            trigger,
            repeat: None,
            summary: None,
            description: None,
            extra: Vec::new(),
            components: Vec::new(),
            line: None,
        }
    }

    /// The same alarm, firing `count` times more after it first fires,
    /// `every` apart: its `REPEAT` and `DURATION`. A repeat is later than
    /// the one before, so a length back is taken as the same length forward.
    #[must_use]
    pub const fn with_repeat(mut self, count: u32, every: Duration) -> Self {
        self.repeat = Some((count, Duration::new(false, every.days(), every.seconds())));
        self
    }

    /// The same alarm with the subject `summary`, which an `EMAIL` sends.
    #[must_use]
    pub fn with_summary(mut self, summary: &str) -> Self {
        self.summary = Some(summary.to_owned());
        self
    }

    /// The same alarm with the text `description`, which a `DISPLAY` shows
    /// and an `EMAIL` sends.
    #[must_use]
    pub fn with_description(mut self, description: &str) -> Self {
        self.description = Some(description.to_owned());
        self
    }

    /// The same alarm with `property` after its other properties, such as
    /// an `ATTENDEE` an `EMAIL` is sent to.
    #[must_use]
    pub fn with_property(mut self, property: Property) -> Self {
        self.extra.push(property);
        self
    }

    /// The same alarm holding `component`.
    #[must_use]
    pub fn with_component(mut self, component: Component) -> Self {
        self.components.push(component);
        self
    }

    /// The alarm `component` holds, which is a `VALARM`.
    ///
    /// # Errors
    ///
    /// [`Kind::Value`] where an `ACTION`, a `TRIGGER`, a `REPEAT` or a
    /// `DURATION` is given twice or cannot be read, on its line; where it
    /// has no `ACTION` or no `TRIGGER`, on the line of its `BEGIN`; and where
    /// it has a `REPEAT` without a `DURATION` or the reverse, on the line of
    /// the one it has.
    pub fn read(component: &Component) -> Result<Self, Error> {
        let mut action = None;
        let mut trigger = None;
        let mut repeat = None;
        let mut every = None;
        let mut alarm = Self::new(Action::Display, Trigger::At(Timestamp::UNIX_EPOCH));
        for property in component.properties() {
            let refused = || Error::at(Kind::Value, property.place());
            let once = |slot: bool| if slot { Err(refused()) } else { Ok(()) };
            match property.name() {
                "ACTION" => {
                    once(action.is_some())?;
                    action = Some(Action::from_word(property.value()));
                }
                "TRIGGER" => {
                    once(trigger.is_some())?;
                    trigger = Some(Trigger::read(property).ok_or_else(refused)?);
                }
                "REPEAT" => {
                    once(repeat.is_some())?;
                    repeat = Some(number(property.value()).ok_or_else(refused)?);
                }
                "DURATION" => {
                    once(every.is_some())?;
                    let length = Duration::parse(property.value())
                        .filter(|length| !length.negative())
                        .ok_or_else(refused)?;
                    every = Some(length);
                }
                "SUMMARY" if fill(&mut alarm.summary, || Some(property.as_text())) => {}
                "DESCRIPTION" if fill(&mut alarm.description, || Some(property.as_text())) => {}
                _ => alarm.extra.push(property.clone()),
            }
        }
        let missing = || Error::at(Kind::Value, component.place());
        let place_of = |name: &str| component.find(name).and_then(Property::place);
        alarm.action = action.ok_or_else(missing)?;
        alarm.trigger = trigger.ok_or_else(missing)?;
        alarm.repeat = match (repeat, every) {
            (Some(count), Some(every)) => Some((count, every)),
            (None, None) => None,
            (Some(_), None) => return Err(Error::at(Kind::Value, place_of("REPEAT"))),
            (None, Some(_)) => return Err(Error::at(Kind::Value, place_of("DURATION"))),
        };
        alarm.components = component.components().to_vec();
        alarm.line = component.line();
        Ok(alarm)
    }

    /// The component that writes it: `ACTION`, `TRIGGER`, `REPEAT` and
    /// `DURATION`, `SUMMARY` and `DESCRIPTION` first, in that order, then
    /// every other property and every component it holds.
    ///
    /// # Errors
    ///
    /// [`Kind::Year`] where its moment is outside the years 0 to 9999.
    pub fn to_component(&self) -> Result<Component, Error> {
        let trigger = self
            .trigger
            .property()
            .ok_or_else(|| Error::whole(Kind::Year))?;
        let mut component = Component::new(ALARM)
            .with_property(Property::raw("ACTION", self.action.word()))
            .with_property(trigger);
        if let Some((count, every)) = self.repeat {
            component = component
                .with_property(Property::raw("REPEAT", &count.to_string()))
                .with_property(Property::raw("DURATION", &every.to_string()));
        }
        for (name, text) in [
            ("SUMMARY", &self.summary),
            ("DESCRIPTION", &self.description),
        ] {
            if let Some(text) = text {
                component = component.with_property(Property::text(name, text));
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

    /// What it does, `ACTION`.
    #[must_use]
    pub const fn action(&self) -> &Action {
        &self.action
    }

    /// When it fires, `TRIGGER`.
    #[must_use]
    pub const fn trigger(&self) -> &Trigger {
        &self.trigger
    }

    /// How many times more it fires after it first does, and how far apart,
    /// `REPEAT` and `DURATION`.
    #[must_use]
    pub const fn repeat(&self) -> Option<(u32, Duration)> {
        self.repeat
    }

    /// Its subject, `SUMMARY`.
    #[must_use]
    pub fn summary(&self) -> Option<&str> {
        self.summary.as_deref()
    }

    /// Its text, `DESCRIPTION`.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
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

/// What it does and when, and how many other things it holds, never what
/// it says.
impl fmt::Debug for Alarm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Alarm")
            .field("action", &self.action)
            .field("trigger", &self.trigger)
            .field("repeat", &self.repeat)
            .field("summary", &self.summary.is_some())
            .field("description", &self.description.is_some())
            .field("extra", &self.extra.len())
            .field("components", &self.components.len())
            .field("line", &self.line)
            .finish()
    }
}

/// An instant an alarm fires at: which alarm of which event, for which time
/// the event happens, and which of its repeats it is.
///
/// Its alarm is shared with every other firing of it, as an alarm may hold
/// a long text and many attachments and fire thousands of times.
#[derive(Debug, Clone, PartialEq)]
pub struct Firing {
    event: Arc<Event>,
    occurrence: Option<Occurrence>,
    index: usize,
    alarm: Arc<Alarm>,
    repeat: u32,
    at: Timestamp,
}

impl Firing {
    /// The instant it fires at.
    #[must_use]
    pub const fn at(&self) -> Timestamp {
        self.at
    }

    /// The event whose alarm it is: the recurring one, or the override
    /// that replaces the time it is set from.
    #[must_use]
    pub fn event(&self) -> &Event {
        &self.event
    }

    /// The time of the event it is set from; nothing for an alarm set at a
    /// moment, which is the event's whatever times it happens.
    #[must_use]
    pub const fn occurrence(&self) -> Option<&Occurrence> {
        self.occurrence.as_ref()
    }

    /// The alarm that fires.
    #[must_use]
    pub fn alarm(&self) -> &Alarm {
        &self.alarm
    }

    /// Which of the event's alarms it is, from 0, in the order
    /// [`Event::alarms`] lists them.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    /// Which repeat it is: 0 the first time the alarm fires, 1 the first
    /// time it fires again.
    #[must_use]
    pub const fn repeat(&self) -> u32 {
        self.repeat
    }
}

/// The instants a calendar's alarms fire at within a window, in order, and
/// whether a bound of work cut the answer short.
///
/// The alarms of an event that cannot be read are passed over, and
/// [`unread`](Self::unread) says why.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Alarms {
    fired: Vec<Firing>,
    unread: Vec<Error>,
    cut_short: bool,
    /// How many instants were worked out: the work of the answer, which
    /// the tests bound.
    #[cfg(test)]
    pub(crate) tried: usize,
}

impl Alarms {
    /// Every firing, in the order of the instants they fire at, those at
    /// one instant in the order of their events' times, of the alarms in
    /// each event, and of their repeats; an alarm set at a moment after
    /// every alarm set from a time.
    #[must_use]
    pub fn fired(&self) -> &[Firing] {
        &self.fired
    }

    /// Why each event that is passed over cannot be read, and on which line,
    /// in the order of the file, as
    /// [`Expansion::unread`](crate::Expansion::unread) says. None of its
    /// alarms is answered, one set at a moment neither.
    #[must_use]
    pub fn unread(&self) -> &[Error] {
        &self.unread
    }

    /// The same, read strictly: refused where an event is passed over.
    ///
    /// # Errors
    ///
    /// Why the first event of the file that cannot be read is not.
    pub fn strict(self) -> Result<Self, Error> {
        whole(&self.unread)?;
        Ok(self)
    }

    /// Whether a bound of work stopped it: the expansion of the events was
    /// cut short, more than [`MOST_FIRINGS`] were found, or
    /// [`MOST_FIRINGS_TRIED`] instants were worked out. Those answered are
    /// the earliest found, as an expansion's occurrences are, so a caller
    /// that pages through windows from the last firing answered misses
    /// none; an alarm set at a moment is looked at as one set from a time
    /// is. What is answered is right, but there may be more.
    #[must_use]
    pub const fn cut_short(&self) -> bool {
        self.cut_short
    }
}

/// A length's seconds, its days taken as 24 hours each, signed.
fn seconds_of(length: Duration) -> i64 {
    let seconds = i64::from(length.days())
        .saturating_mul(DAY)
        .saturating_add(i64::from(length.seconds()));
    if length.negative() {
        seconds.saturating_neg()
    } else {
        seconds
    }
}

/// The instant `times` times `length` after `base`: its days on `zone`'s
/// clock and its seconds exact, as RFC 5545 counts a length; nothing
/// outside the instants there are.
fn shifted(zone: &Zone, base: Timestamp, length: Duration, times: i64) -> Option<Timestamp> {
    let sign = if length.negative() { -1 } else { 1 };
    let days = i64::from(length.days())
        .saturating_mul(times)
        .saturating_mul(sign);
    let seconds = i64::from(length.seconds())
        .saturating_mul(times)
        .saturating_mul(sign);
    let moved = if days == 0 {
        base
    } else {
        let wall = zone.wall(base)?;
        zone.instant(to_wall(
            of_wall(wall).saturating_add(days.saturating_mul(DAY)),
        )?)?
    };
    Timestamp::from_second(moved.as_second().checked_add(seconds)?).ok()
}

/// The earliest firings found so far, at most one past [`MOST_FIRINGS`].
struct Found<'a> {
    window: &'a Window,
    /// The firings held, by the instant each fires at and then the order it
    /// was found in, which is the order of those at one instant: the latest
    /// is let go once one past the most answered are held.
    kept: BTreeMap<(Timestamp, u64), Firing>,
    /// How many firings in the window were found, held or not.
    counted: u64,
    /// How many instants were worked out.
    tried: usize,
    /// Whether [`MOST_FIRINGS_TRIED`] were, after which none is.
    spent: bool,
}

impl Found<'_> {
    /// The instant the latest firing held fires at, once one past the most
    /// answered are held: one found at it or later is let go at once.
    fn latest_held(&self) -> Option<Timestamp> {
        if self.kept.len() > MOST_FIRINGS {
            self.kept.last_key_value().map(|((at, _), _)| *at)
        } else {
            None
        }
    }

    /// Holds `firing` where it is among the earliest found: the latest held
    /// is let go for it once one past the most answered are held.
    fn keep(&mut self, firing: Firing) {
        self.kept.insert((firing.at, self.counted), firing);
        self.counted = self.counted.saturating_add(1);
        if self.kept.len() > MOST_FIRINGS.saturating_add(1) {
            self.kept.pop_last();
        }
    }

    /// Counts one more instant to work out and says whether to: not past
    /// the most that are worked out, which cuts the answer short. One asked
    /// for past them is counted too, so that the count says where the
    /// asking stopped.
    fn tries(&mut self) -> bool {
        self.tried = self.tried.saturating_add(1);
        if self.tried > MOST_FIRINGS_TRIED {
            self.spent = true;
            return false;
        }
        true
    }

    /// Each time `alarm`, the `index`th of `event`, fires within the
    /// window, from `first` on and every repeat after it, read on `zone`'s
    /// clock; the repeats before the window are counted past, not walked.
    /// Repeats a length of seconds apart, or none, are each no earlier than
    /// the one before, so once one is let go as no earlier than the latest
    /// held, so is every one after it, and none is worked out.
    fn repeats(
        &mut self,
        (event, occurrence): (&Arc<Event>, Option<&Occurrence>),
        (index, alarm): (usize, &Arc<Alarm>),
        first: Timestamp,
        zone: &Zone,
    ) {
        let (count, every) = alarm.repeat().unwrap_or_default();
        let step = seconds_of(every);
        let behind = self
            .window
            .from()
            .as_second()
            .saturating_sub(first.as_second());
        let skipped = if step == 0 {
            0
        } else if every.days() == 0 {
            // Seconds are exact, so the first repeat in the window is known.
            behind
                .saturating_add(step.saturating_sub(1))
                .div_euclid(step)
        } else {
            // Days on a clock are a day give or take its changes.
            behind.saturating_sub(SLACK).div_euclid(step)
        };
        let Ok(skipped) = u32::try_from(skipped.max(0)) else {
            return;
        };
        for repeat in skipped..=count {
            if !self.tries() {
                return;
            }
            let Some(at) = shifted(zone, first, every, i64::from(repeat)) else {
                return;
            };
            if at >= self.window.until() {
                return;
            }
            if at >= self.window.from() {
                if every.days() == 0
                    && step >= 0
                    && self.latest_held().is_some_and(|latest| at >= latest)
                {
                    return;
                }
                self.keep(Firing {
                    event: Arc::clone(event),
                    occurrence: occurrence.cloned(),
                    index,
                    alarm: Arc::clone(alarm),
                    repeat,
                    at,
                });
            } else if step == 0 {
                // Every repeat is at the same instant, before the window.
                return;
            }
        }
    }

    /// Keeps the firings of `alarms`, those of the event `occurrence` is a
    /// time of that are set from its start or its end, and says whether more
    /// may be tried: once none may, no later occurrence is tried either.
    fn relative(&mut self, occurrence: &Occurrence, alarms: &[FromTime]) -> bool {
        let event = occurrence.shared();
        for (index, alarm, offset, related) in alarms {
            if !self.tries() {
                return false;
            }
            let base = match related {
                Related::Start => occurrence.starts(),
                Related::End => occurrence.ends(),
            };
            if let Some(first) = shifted(occurrence.zone(), base, *offset, 1) {
                let zone = occurrence.zone();
                self.repeats((event, Some(occurrence)), (*index, alarm), first, zone);
            }
        }
        true
    }

    /// Keeps the firings of `alarms`, those of `event` that are set at an
    /// instant, read in `utc`.
    fn absolute(&mut self, event: &Arc<Event>, alarms: &[AtMoment], utc: &Zone) {
        for (index, alarm, at) in alarms {
            self.repeats((event, None), (*index, alarm), *at, utc);
        }
    }
}

/// An alarm set from a time of its event: which of the event's it is, how
/// far from the time, and from which end of it.
type FromTime = (usize, Arc<Alarm>, Duration, Related);

/// An alarm set at an instant: which of its event's it is, and the instant.
type AtMoment = (usize, Arc<Alarm>, Timestamp);

/// An event's alarms, those set from a time of it apart from those set at
/// an instant.
///
/// An event may have ten thousand times and as many alarms as its file has
/// components, and one set at an instant fires whatever the times are. So
/// each time looks at the first alone: to pass the others over at each time
/// would be work the instants tried do not count.
#[derive(Debug, Default, PartialEq)]
struct Apart {
    from_a_time: Vec<FromTime>,
    at_a_moment: Vec<AtMoment>,
}

impl Apart {
    /// The alarms of `event`, each copied once.
    fn of(event: &Event) -> Self {
        let mut apart = Self::default();
        for (index, alarm) in event.alarms().iter().enumerate() {
            let shared = Arc::new(alarm.clone());
            match alarm.trigger() {
                Trigger::Relative { offset, related } => {
                    apart.from_a_time.push((index, shared, *offset, *related));
                }
                Trigger::At(at) => apart.at_a_moment.push((index, shared, *at)),
            }
        }
        apart
    }
}

/// Each event's alarms, by the event they are of: taken apart once for all
/// the times of the event and all their firings.
#[derive(Default)]
struct Shared(BTreeMap<*const Event, Apart>);

impl Shared {
    /// The alarms of `event`.
    fn of(&mut self, event: &Arc<Event>) -> &Apart {
        self.0
            .entry(Arc::as_ptr(event))
            .or_insert_with(|| Apart::of(event))
    }
}

/// How far the alarms of `events` reach from the time each is set from,
/// in seconds: back to the earliest one fires before it, its repeats with
/// it, and ahead to the latest one fires after it.
fn reaches<'a>(events: impl Iterator<Item = &'a Arc<Event>>) -> (i64, i64) {
    let (mut back, mut ahead) = (0_i64, 0_i64);
    for alarm in events.flat_map(|event| event.alarms()) {
        if let Trigger::Relative { offset, .. } = alarm.trigger() {
            let offset = seconds_of(*offset);
            let repeats = alarm.repeat().map_or(0, |(count, every)| {
                i64::from(count).saturating_mul(seconds_of(every))
            });
            back = back.max(offset.saturating_add(repeats));
            ahead = ahead.max(offset.saturating_neg());
        }
    }
    (back, ahead)
}

/// The instants the alarms of the events `calendar` holds fire at within
/// `window`, each `TZID` read as the calendar defines it or as `lookup`
/// answers.
///
/// An alarm set from a time may fire in the window for a time outside it,
/// a day before an event just after it or an hour after one just before,
/// so the events are expanded in the window widened by the furthest any
/// alarm reaches either way, three days more for the days a clock may
/// count, and each firing is then kept where it is in the window. A
/// cancelled event's alarms do not fire, as it does not happen.
pub(crate) fn fired(
    calendar: &Component,
    window: &Window,
    lookup: &dyn Fn(&str) -> Option<TimeZone>,
) -> Alarms {
    let held = Held::of(calendar);
    let (back, ahead) = reaches(held.events());
    let widened = window.widened(back.saturating_add(SLACK), ahead.saturating_add(SLACK));
    let (expansion, events) = expand_held(held, calendar, &widened, lookup);
    let mut found = Found {
        window,
        kept: BTreeMap::new(),
        counted: 0,
        tried: 0,
        spent: false,
    };
    let mut shared = Shared::default();
    let cancelled = |event: &Event| event.status() == Some(Status::Cancelled);
    for occurrence in expansion.occurrences() {
        let event = occurrence.shared();
        if !cancelled(event) && !found.relative(occurrence, &shared.of(event).from_a_time) {
            break;
        }
    }
    // An alarm at an instant fires from it alone, whatever the times of its
    // event, so these are as many as the alarms in the file, and only the
    // repeats each looks at are tried.
    let utc = Zone::Database(TimeZone::UTC);
    for event in events.iter().filter(|event| !cancelled(event)) {
        found.absolute(event, &shared.of(event).at_a_moment, &utc);
    }
    let mut fired: Vec<Firing> = found.kept.into_values().collect();
    let cut_short = expansion.cut_short() || fired.len() > MOST_FIRINGS || found.spent;
    fired.truncate(MOST_FIRINGS);
    Alarms {
        fired,
        unread: expansion.unread().to_vec(),
        cut_short,
        #[cfg(test)]
        tried: found.tried,
    }
}

#[cfg(test)]
mod tests;
