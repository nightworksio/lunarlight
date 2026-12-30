//! The wall-clock times a rule names from a start, period by period, within
//! a bound of work.
//!
//! A rule is read on the wall clock of its start, as RFC 5545 asks: a
//! weekly meeting at nine stays at nine when the clocks change. So its times
//! are found here as wall clocks, and placed in a zone by the caller.
//!
//! Each period of the rule (a year, a month, a week, a day, or for a rule
//! of hours, minutes or seconds a day of them) is taken in turn, every
//! `INTERVAL`-th one from the start's. Its days are every day of the period
//! that passes each `BY` part about days, which is the same as RFC 5545's
//! expanding and limiting, once its defaults from the start are set: a
//! yearly rule with no day named is on the start's month and day of the
//! month, a monthly one on the start's day of the month, a weekly one on the
//! start's weekday. Its times of day are those `BYHOUR`, `BYMINUTE` and
//! `BYSECOND` name, the start's where they name none. The period's times
//! are each of its days at each time of day, in order, and are reached one
//! at a time: `BYSETPOS` finds the one at a place from its day and its time
//! of day by arithmetic, so a period of every second of a year costs no more
//! than the times it picks, and is never listed.
//!
//! A walk is asked for the times from a wall clock on, the earliest that
//! can matter to its caller, and names none before it. A rule with no
//! `COUNT` is walked from the period that holds that clock, found by
//! arithmetic. One with a `COUNT` numbers its times from its start. Where
//! each of its periods holds as many times, as a rule of days with no `BY`
//! part about days does, or a monthly one of days of the month that every
//! month has, the periods between the start's and that clock's are counted
//! by division, as a rule with no `COUNT` jumps them. Else they are each
//! taken from the start's, and the times of one before that clock are
//! counted by how many there are, not one at a time. Within a period, the
//! place of its first time at or after that clock, or after the start, is
//! found by a search over its days and then over its times of day, so no
//! time before it is reached.
//!
//! The work is bounded whatever the rule: a walk ends once it has named
//! [`MOST_TIMES`] times, or once the days of the periods it has examined
//! would pass a 400-year cycle of the calendar, [`CYCLE`] days, and then
//! says it was cut short. A period's days are its year's, month's or week's,
//! or the one day, and a rule of hours, minutes or seconds examines each day
//! that holds a period it counts. A rule that names a day there is none
//! of, as the 30th of February, is walked to that bound and no further.
//!
//! A file holds as many rules as it has properties, so the bounds of one
//! walk are no bound of all of them. The walks of one expansion, its
//! zones' among them, share a [`Budget`]: [`MOST_TIMES_OF_AN_EXPANSION`]
//! times named and [`MOST_STEPS_OF_AN_EXPANSION`] steps taken, a step
//! being a day examined or a time of day a rule lays out before its first
//! day, as both cost about the same. A period wholly before the earliest
//! time that matters names nothing and is only counted. A year whose first
//! weekday and whose leap years around it, or a month whose number, first
//! weekday and length, are those of one whose days were examined holds as
//! many days as that one, so it is counted from it in one step: a calendar
//! of hundreds of counted rules from decades ago examines a few dozen
//! periods of each, and leaves the rest to the walks after them. A week or
//! a day is examined, a step a day, being few. A walk that would spend past
//! what is left is cut short there, and each walk after it at once. An expansion takes a time for
//! each `RDATE` and a step for each `EXDATE` from the same budget, as a
//! file may name a million of either.

use std::collections::BTreeMap;

use jiff::civil::DateTime;
use lunarlight_calendar as calendar;

use crate::days::{CYCLE, DAY, first_of, of_wall, to_wall, year_length};
use crate::rule::{Frequency, Rule};

/// The most times one walk names before it is cut short.
pub(crate) const MOST_TIMES: usize = 10_000;

/// The most times the walks of one expansion name together.
///
/// Twenty thousand rules of every second would each name [`MOST_TIMES`],
/// two hundred million in all, so the walks share this bound. It is twenty
/// walks' worth: an expansion walks each rule no further than the latest
/// time it may still answer, so a calendar of thousands of recurring
/// events names a few times [`MOST_TIMES`] in all, and only a file made to
/// spin comes near it.
pub(crate) const MOST_TIMES_OF_AN_EXPANSION: usize = 200_000;

/// The most steps the walks of one expansion take together: each day a
/// walk examines, and each time of day a rule lays out, a rule of every
/// second laying out the 86,400 of a day.
///
/// A rule that names a day there is none of examines a whole 400-year
/// cycle before it ends, and a file may hold tens of thousands of them, so
/// the walks share this bound: as many steps as 32 such walks take, which
/// is past what thousands of recurring events take over years of a window.
pub(crate) const MOST_STEPS_OF_AN_EXPANSION: i64 = CYCLE.saturating_mul(32);

/// What the walks of one expansion may still do together: the times they
/// may name, and the steps they may take. Each walk is handed what is left
/// and takes its own work from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Budget {
    times: usize,
    steps: i64,
}

impl Budget {
    /// The whole budget of one expansion.
    pub(crate) const fn new() -> Self {
        Self {
            times: MOST_TIMES_OF_AN_EXPANSION,
            steps: MOST_STEPS_OF_AN_EXPANSION,
        }
    }

    /// Takes one time to name and says so, or, where none is left, says
    /// not.
    pub(crate) const fn names(&mut self) -> bool {
        if self.times == 0 {
            return false;
        }
        self.times = self.times.saturating_sub(1);
        true
    }

    /// Takes `steps` and says so, or, where fewer are left, takes none and
    /// says not.
    pub(crate) const fn takes(&mut self, steps: i64) -> bool {
        if steps > self.steps {
            return false;
        }
        self.steps = self.steps.saturating_sub(steps);
        true
    }
}

/// What a walk found: the times in order, from the start on, and whether a
/// bound of work ended it before its rule or its window did.
#[derive(Debug, Default)]
pub(crate) struct Walked {
    pub(crate) times: Vec<DateTime>,
    pub(crate) cut_short: bool,
    /// How many times were offered, the start among them: the work of the
    /// walk, which the tests bound.
    #[cfg(test)]
    pub(crate) offered: usize,
    /// How many days were looked at by the rule's parts about days, which
    /// the tests hold to the steps taken for them.
    #[cfg(test)]
    pub(crate) checked: i64,
}

/// Where a walk starts and ends: the times it names are between the two.
pub(crate) struct Ends<'a> {
    /// The earliest time that matters, as seconds from 1970 on the wall
    /// clock: no time before it is named. Nothing names every time from
    /// the start, for a caller to whom an early time matters however long
    /// ago it was.
    pub(crate) from: Option<i64>,
    /// The last time that matters, as seconds from 1970 on the wall clock:
    /// a walk ends at the first time after it, and passes no period that
    /// starts after it.
    pub(crate) last: i64,
    /// Whether a time is past the rule's `UNTIL`.
    pub(crate) past_until: &'a dyn Fn(DateTime) -> bool,
}

/// What a step of a walk says.
enum Step {
    Go,
    Done,
    CutShort,
}

/// The times `rule` names from `start`, a day's start being one at
/// midnight, within `ends`, its work taken from `budget`. The start is the
/// first time of the recurrence whether the rule names it or not, and
/// counts toward its `COUNT`; it is not among the times answered.
pub(crate) fn walk(rule: &Rule, start: DateTime, ends: &Ends<'_>, budget: &mut Budget) -> Walked {
    let mut walk = Walk::new(rule, start, ends, *budget);
    match rule.frequency() {
        Frequency::Secondly | Frequency::Minutely | Frequency::Hourly => walk.within_days(),
        _ => walk.periods(),
    }
    *budget = walk.budget;
    walk.walked
}

/// A walk under way.
struct Walk<'a> {
    rule: &'a Rule,
    ends: &'a Ends<'a>,
    /// The start, as seconds from 1970 on its wall clock.
    start: i64,
    start_day: i64,
    /// The times found so far, the start counted, for `COUNT`.
    counted: u64,
    /// The days of the periods examined so far.
    examined: i64,
    /// The rule's days, its defaults set.
    filter: Filter,
    /// How many days pass the rule in a period of each shape examined, so
    /// that a later period of the shape before the earliest time that
    /// matters is counted without its days being examined.
    shapes: BTreeMap<Shape, usize>,
    /// What the walks of its expansion may still do, this one's work
    /// taken from it as it goes.
    budget: Budget,
    walked: Walked,
}

/// What decides which days of a period pass a rule: periods of one shape
/// hold as many of them.
type Shape = [i64; 4];

/// The `BY` parts about days, with the defaults from the start.
struct Filter {
    frequency: Frequency,
    months: Vec<i64>,
    weeks: Vec<i64>,
    year_days: Vec<i64>,
    month_days: Vec<i64>,
    /// Each weekday, Monday as 0, with its ordinal or 0 for every one.
    days: Vec<(i64, i64)>,
    week_start: i64,
}

impl Filter {
    fn new(rule: &Rule, start_day: i64) -> Self {
        let (_, start_month, start_date) = calendar::civil(start_day);
        let widen = |values: &[i8]| values.iter().map(|value| i64::from(*value)).collect();
        let mut filter = Self {
            frequency: rule.frequency(),
            months: rule
                .months()
                .iter()
                .map(|month| i64::from(*month))
                .collect(),
            weeks: widen(rule.weeks()),
            year_days: rule.year_days().iter().map(|day| i64::from(*day)).collect(),
            month_days: widen(rule.month_days()),
            days: rule
                .days()
                .iter()
                .map(|day| {
                    (
                        i64::from(day.weekday().to_monday_zero_offset()),
                        i64::from(day.ordinal().unwrap_or(0)),
                    )
                })
                .collect(),
            week_start: i64::from(rule.week_start().to_monday_zero_offset()),
        };
        let named = !(filter.weeks.is_empty()
            && filter.year_days.is_empty()
            && filter.month_days.is_empty()
            && filter.days.is_empty());
        if !named {
            match filter.frequency {
                Frequency::Yearly => {
                    if filter.months.is_empty() {
                        filter.months = vec![start_month];
                    }
                    filter.month_days = vec![start_date];
                }
                Frequency::Monthly => filter.month_days = vec![start_date],
                Frequency::Weekly => filter.days = vec![(calendar::weekday(start_day), 0)],
                _ => {}
            }
        }
        filter
    }

    /// Whether the day `day` passes every part.
    fn passes(&self, day: i64) -> bool {
        let (year, month, date) = calendar::civil(day);
        let month_first = first_of(year, month);
        let month_last =
            month_first.saturating_add(calendar::days_in(year, month).saturating_sub(1));
        let year_first = first_of(year, 1);
        let year_day = day.saturating_sub(year_first).saturating_add(1);
        let from_end = |at: i64, length: i64| at.saturating_sub(length).saturating_sub(1);
        if !self.months.is_empty() && !self.months.contains(&month) {
            return false;
        }
        if !self.weeks.is_empty() && !self.in_weeks(day, year) {
            return false;
        }
        if !self.year_days.is_empty()
            && !self.year_days.contains(&year_day)
            && !self
                .year_days
                .contains(&from_end(year_day, year_length(year)))
        {
            return false;
        }
        if !self.month_days.is_empty()
            && !self.month_days.contains(&date)
            && !self
                .month_days
                .contains(&from_end(date, calendar::days_in(year, month)))
        {
            return false;
        }
        if self.days.is_empty() {
            return true;
        }
        // An nth weekday is counted in its month, or in its year where a
        // yearly rule names no month.
        let (first, last) = if self.frequency == Frequency::Yearly && self.months.is_empty() {
            (
                year_first,
                year_first.saturating_add(year_length(year).saturating_sub(1)),
            )
        } else {
            (month_first, month_last)
        };
        let nth = day.saturating_sub(first).div_euclid(7).saturating_add(1);
        let nth_from_end = last.saturating_sub(day).div_euclid(7).saturating_add(1);
        let today = calendar::weekday(day);
        self.days.iter().any(|(weekday, ordinal)| {
            *weekday == today
                && (*ordinal == 0 || *ordinal == nth || *ordinal == nth_from_end.saturating_neg())
        })
    }

    /// The first day of week 1 of `year`: the day the week starts on, of
    /// the week that holds the 4th of January, so that it has at least four
    /// days of the year.
    fn week_one(&self, year: i64) -> i64 {
        let fourth = first_of(year, 1).saturating_add(3);
        fourth.saturating_sub(
            calendar::weekday(fourth)
                .saturating_sub(self.week_start)
                .rem_euclid(7),
        )
    }

    /// Whether `day`, of the calendar year `year`, is in a week `BYWEEKNO`
    /// names. A day is in the week of the year its week belongs to, which
    /// for the first and last days of a year may be the year before or
    /// after, and a negative week counts back from that year's last.
    fn in_weeks(&self, day: i64, year: i64) -> bool {
        let mut owner = year;
        if day < self.week_one(year) {
            owner = year.saturating_sub(1);
        } else if day >= self.week_one(year.saturating_add(1)) {
            owner = year.saturating_add(1);
        }
        let first = self.week_one(owner);
        let weeks = self
            .week_one(owner.saturating_add(1))
            .saturating_sub(first)
            .div_euclid(7);
        let week = day.saturating_sub(first).div_euclid(7).saturating_add(1);
        let back = week.saturating_sub(weeks).saturating_sub(1);
        self.weeks.contains(&week) || self.weeks.contains(&back)
    }

    /// How many days each period holds where every period of the rule holds
    /// as many, known without looking at one: a day with no part, a week of
    /// the weekdays named, a month of days of the month every month has, a
    /// year of those in each month named, or of days of the year every year
    /// has. `None` where the parts may pass more days in one period than in
    /// another, as a month's Mondays, a 29th of February or a `BYMONTH`
    /// that limits a monthly rule do. RFC 5545 allows no other part about
    /// days on a rule of its frequency than those looked at, and a rule holds
    /// each of its lists sorted and each value once, so a list's length is
    /// how many it names.
    fn days_of_each(&self) -> Option<usize> {
        match self.frequency {
            Frequency::Daily if none(&[&self.months, &self.month_days]) && self.days.is_empty() => {
                Some(1)
            }
            Frequency::Weekly if self.months.is_empty() => Some(self.days.len()),
            Frequency::Monthly if self.months.is_empty() && self.days.is_empty() => {
                in_every(&self.month_days, SHORTEST_MONTH)
            }
            Frequency::Yearly if none(&[&self.weeks, &self.year_days]) && self.days.is_empty() => {
                let months = if self.months.is_empty() {
                    12
                } else {
                    self.months.len()
                };
                in_every(&self.month_days, SHORTEST_MONTH).map(|days| days.saturating_mul(months))
            }
            Frequency::Yearly
                if none(&[&self.months, &self.weeks, &self.month_days]) && self.days.is_empty() =>
            {
                in_every(&self.year_days, SHORTEST_YEAR)
            }
            _ => None,
        }
    }

    /// What decides which days of the period from `first_day`, `length`
    /// days long, pass the rule, where that is known: of a year, its first
    /// weekday and the lengths of it and the years either side, which place
    /// its weeks; of a month, its number, its first weekday and its length.
    /// `None` for a week or a day, which are examined, being a few days.
    fn shape(&self, first_day: i64, length: i64) -> Option<Shape> {
        let weekday = calendar::weekday(first_day);
        let (year, month, _) = calendar::civil(first_day);
        match self.frequency {
            Frequency::Yearly => Some([
                weekday,
                year_length(year.saturating_sub(1)),
                length,
                year_length(year.saturating_add(1)),
            ]),
            Frequency::Monthly if none(&[&self.weeks, &self.year_days]) => {
                Some([weekday, month, length, 0])
            }
            _ => None,
        }
    }
}

/// The days of the shortest month, February's of a common year.
const SHORTEST_MONTH: i64 = 28;

/// The days of a common year.
const SHORTEST_YEAR: i64 = 365;

/// Whether each of `parts` names nothing.
fn none(parts: &[&[i64]]) -> bool {
    parts.iter().all(|part| part.is_empty())
}

/// How many days `values`, at least one, names in every month, or year,
/// of at least `least` days, where that is known: each counted from the
/// start, or each from the end, and each within `least`, so that each names
/// a day of its own in every one. Counted from both ends, the 28th and the
/// last are one day in a February of 28 days and two in every other month.
/// The defaults from the start name a day of the month where a rule names
/// no day, so a list looked at here names one.
fn in_every(values: &[i64], least: i64) -> Option<usize> {
    let from_start = values.iter().all(|value| (1..=least).contains(value));
    let from_end = values
        .iter()
        .all(|value| (least.saturating_neg()..=-1).contains(value));
    (from_start || from_end).then_some(values.len())
}

/// The values of `named`, or `fallback` where it names none, as numbers. A
/// second of 60 is left out, as no clock shows one.
fn or_else(named: &[u8], fallback: impl IntoIterator<Item = i64>) -> Vec<i64> {
    if named.is_empty() {
        fallback.into_iter().collect()
    } else {
        named
            .iter()
            .map(|value| i64::from(*value))
            .filter(|value| *value < 60)
            .collect()
    }
}

/// The ones of `values` `positions` name, counted from one and from the
/// end where negative, in order and each once: `BYSETPOS` over a list of
/// `count` things the caller holds by place.
fn positioned(positions: &[i16], count: usize) -> Vec<usize> {
    let count = i64::try_from(count).unwrap_or(i64::MAX);
    let mut places: Vec<usize> = positions
        .iter()
        .filter_map(|position| {
            let position = i64::from(*position);
            // One above 0 counts from the first, and one below from the
            // last. 0 names no place: it is counted from the last, which
            // puts it past the end, where nothing is.
            let place = match position {
                1.. => position.saturating_sub(1),
                _ => count.saturating_add(position),
            };
            (0..count)
                .contains(&place)
                .then(|| usize::try_from(place).ok())
                .flatten()
        })
        .collect();
    places.sort_unstable();
    places.dedup();
    places
}

/// The times of a period: each of its days at each time of day, or each of
/// a day's hours, minutes or seconds at each time within one, in order. It
/// is held as the two lists, so that the time at a place, and the place of
/// the first time from a given one, are found without those before it.
struct Grid<'g> {
    /// The days, or the places of the hours, minutes or seconds in their
    /// day, each sorted and once.
    units: &'g [i64],
    /// What a unit's place is counted from: 0 for a day, else the place of
    /// its day's first unit, from 1970.
    base: i64,
    /// The seconds of a unit.
    seconds: i64,
    /// The times within a unit, as seconds from its start, each less than
    /// a unit, sorted and once.
    within: &'g [i64],
}

impl Grid<'_> {
    /// How many times the period holds.
    fn len(&self) -> usize {
        self.units.len().saturating_mul(self.within.len())
    }

    /// The start of the unit `unit`, as seconds from 1970 on the wall clock.
    fn start_of(&self, unit: i64) -> i64 {
        self.base.saturating_add(unit).saturating_mul(self.seconds)
    }

    /// The time at `place`, as seconds from 1970 on the wall clock: the
    /// unit `place / within`, at the time within it `place % within`.
    fn at(&self, place: usize) -> Option<i64> {
        let unit = self.units.get(place.checked_div(self.within.len())?)?;
        let within = self.within.get(place.checked_rem(self.within.len())?)?;
        Some(self.start_of(*unit).saturating_add(*within))
    }

    /// How many of its times are before `seconds`: those of each unit whose
    /// last time is, and those of the next unit that are. The times rise
    /// with their place, so each is a search.
    fn before(&self, seconds: i64) -> usize {
        let Some(last) = self.within.last() else {
            return 0;
        };
        let whole = self
            .units
            .partition_point(|unit| self.start_of(*unit).saturating_add(*last) < seconds);
        let part = self.units.get(whole).map_or(0, |unit| {
            let start = self.start_of(*unit);
            self.within
                .partition_point(|within| start.saturating_add(*within) < seconds)
        });
        whole.saturating_mul(self.within.len()).saturating_add(part)
    }
}

/// The places of a period a rule takes, in order: every one where it names
/// no `BYSETPOS`, else those its positions name. The `n`-th of every one is
/// the place `n`, so it holds only how many there are.
enum Places {
    Every(usize),
    Named(Vec<usize>),
}

impl Places {
    /// Those a rule of `positions` takes of `count` places.
    fn new(positions: &[i16], count: usize) -> Self {
        if positions.is_empty() {
            Self::Every(count)
        } else {
            Self::Named(positioned(positions, count))
        }
    }

    /// How many there are.
    fn len(&self) -> usize {
        match self {
            Self::Every(count) => *count,
            Self::Named(places) => places.len(),
        }
    }

    /// The time in `grid` of the place taken `rank`-th.
    fn at(&self, grid: &Grid<'_>, rank: usize) -> Option<i64> {
        match self {
            Self::Every(_) => grid.at(rank),
            Self::Named(places) => grid.at(*places.get(rank)?),
        }
    }

    /// How many of them are of a time in `grid` before `seconds`.
    fn before(&self, grid: &Grid<'_>, seconds: i64) -> usize {
        match self {
            Self::Every(_) => grid.before(seconds),
            Self::Named(places) => {
                places.partition_point(|place| grid.at(*place).is_some_and(|at| at < seconds))
            }
        }
    }
}

impl<'a> Walk<'a> {
    fn new(rule: &'a Rule, start: DateTime, ends: &'a Ends<'a>, budget: Budget) -> Self {
        let start = of_wall(start);
        let start_day = start.div_euclid(DAY);
        Self {
            rule,
            ends,
            start,
            start_day,
            counted: 1,
            examined: 0,
            filter: Filter::new(rule, start_day),
            shapes: BTreeMap::new(),
            budget,
            walked: Walked::default(),
        }
    }

    /// The wall clock of the time `seconds` from 1970 on it, where the time
    /// is within the walk's ends: no later than the last, of the years
    /// `jiff` holds, and not past the rule's `UNTIL`.
    fn within(&self, seconds: i64) -> Option<DateTime> {
        if seconds > self.ends.last {
            return None;
        }
        to_wall(seconds).filter(|wall| !(self.ends.past_until)(*wall))
    }

    /// Offers the time `seconds` from 1970 on the wall clock, the start or
    /// a later one, and says whether to go on.
    fn offer(&mut self, seconds: i64) -> Step {
        #[cfg(test)]
        {
            self.walked.offered = self.walked.offered.saturating_add(1);
        }
        let Some(wall) = self.within(seconds) else {
            return Step::Done;
        };
        if seconds == self.start {
            return Step::Go;
        }
        if let Some(count) = self.rule.count()
            && self.counted >= u64::from(count)
        {
            return Step::Done;
        }
        if self.walked.times.len() >= MOST_TIMES || !self.budget.names() {
            return Step::CutShort;
        }
        self.walked.times.push(wall);
        self.counted = self.counted.saturating_add(1);
        Step::Go
    }

    /// Offers each of `times` in turn, and says whether the walk is over; a
    /// stop for the bound of times is written down.
    fn offer_all(&mut self, times: impl Iterator<Item = i64>) -> bool {
        for at in times {
            match self.offer(at) {
                Step::Go => {}
                Step::Done => return true,
                Step::CutShort => {
                    self.walked.cut_short = true;
                    return true;
                }
            }
        }
        false
    }

    /// Offers the times of `grid` at `places`, and says whether the walk is
    /// over. A time before the start or the earliest that matters is not
    /// offered: the place of the first that is is found by search. Those
    /// after the start are counted toward the `COUNT` by their number, and
    /// the last of them ends the walk where it is past its ends, as the
    /// first such would, the times rising with their place.
    fn offer_places(&mut self, grid: &Grid<'_>, places: &Places) -> bool {
        let from = self
            .ends
            .from
            .map_or(self.start, |from| from.max(self.start));
        let first = places.before(grid, from);
        let passed = first.saturating_sub(places.before(grid, self.start.saturating_add(1)));
        if passed > 0 {
            let last = first.checked_sub(1).and_then(|rank| places.at(grid, rank));
            if last.is_none_or(|seconds| self.within(seconds).is_none()) {
                return true;
            }
            self.counted = self
                .counted
                .saturating_add(u64::try_from(passed).unwrap_or(u64::MAX));
            if self
                .rule
                .count()
                .is_some_and(|count| self.counted > u64::from(count))
            {
                return true;
            }
        }
        self.offer_all((first..places.len()).filter_map(|rank| places.at(grid, rank)))
    }

    /// Whether to stop before a period that starts on `first_day` and is
    /// `length` days long, which are counted as examined where it is not,
    /// taking `steps` from the budget: one a day where its days are to be
    /// examined, one where it is counted from a period of its shape. A stop
    /// for the bound of work is written down.
    fn stops_before(&mut self, first_day: i64, length: i64, steps: i64) -> bool {
        if first_day.saturating_mul(DAY) > self.ends.last {
            return true;
        }
        let examined = self.examined.saturating_add(length);
        if examined > CYCLE || !self.budget.takes(steps) {
            self.walked.cut_short = true;
            return true;
        }
        self.examined = examined;
        false
    }

    /// Takes a step for each time of day `hours`, `minutes` and `seconds`
    /// lay out together, before they are laid out, and says whether there
    /// were as many; where there were not, the walk is cut short.
    fn lays_out(&mut self, hours: &[i64], minutes: &[i64], seconds: &[i64]) -> bool {
        let count = hours
            .len()
            .saturating_mul(minutes.len())
            .saturating_mul(seconds.len());
        if self.budget.takes(i64::try_from(count).unwrap_or(i64::MAX)) {
            return true;
        }
        self.walked.cut_short = true;
        false
    }

    /// The times of day of a rule of days, weeks, months or years, as
    /// seconds from midnight, in order: midnight alone for a day's start;
    /// nothing where the budget cannot lay them out.
    fn times_of_day(&mut self) -> Option<Vec<i64>> {
        let start = self.start.rem_euclid(DAY);
        let hours = or_else(self.rule.hours(), [start.div_euclid(3600)]);
        let minutes = or_else(self.rule.minutes(), [start.rem_euclid(3600).div_euclid(60)]);
        let seconds = or_else(self.rule.seconds(), [start.rem_euclid(60)]);
        if !self.lays_out(&hours, &minutes, &seconds) {
            return None;
        }
        let mut times = Vec::new();
        for hour in &hours {
            for minute in &minutes {
                for second in &seconds {
                    times.push(
                        hour.saturating_mul(3600)
                            .saturating_add(minute.saturating_mul(60))
                            .saturating_add(*second),
                    );
                }
            }
        }
        Some(times)
    }

    /// The first day of the `index`-th period from 1970's, and how many
    /// days it has.
    fn period(&self, index: i64) -> (i64, i64) {
        match self.rule.frequency() {
            Frequency::Yearly => (first_of(index, 1), year_length(index)),
            Frequency::Monthly => {
                let (year, month) = (index.div_euclid(12), index.rem_euclid(12).saturating_add(1));
                (first_of(year, month), calendar::days_in(year, month))
            }
            Frequency::Weekly => (
                index.saturating_mul(7).saturating_add(self.week_offset()),
                7,
            ),
            _ => (index, 1),
        }
    }

    /// The days of the period from `first` of `length` days that pass the
    /// rule's parts about days.
    fn days(&mut self, first: i64, length: i64) -> Vec<i64> {
        #[cfg(test)]
        {
            self.walked.checked = self.walked.checked.saturating_add(length);
        }
        (first..first.saturating_add(length))
            .filter(|day| self.filter.passes(*day))
            .collect()
    }

    /// The shape of the period from `first_day`, `length` days long, where
    /// it is of a rule with a `COUNT` and wholly before the earliest time
    /// that matters, so that it is only counted. `None` for every other,
    /// whose days are examined. The start's is examined before any other,
    /// so it is never counted from one of its shape and the times before
    /// the start in it never counted.
    fn passed_shape(&self, first_day: i64, length: i64) -> Option<Shape> {
        let end = first_day.saturating_add(length).saturating_mul(DAY);
        let passed = self.ends.from.is_some_and(|from| end <= from);
        // Its last second is within the ends, and so is every time it
        // names, which a walk would end at otherwise.
        let within = self.within(end.saturating_sub(1)).is_some();
        if !(passed && within && self.rule.count().is_some()) {
            return None;
        }
        self.filter.shape(first_day, length)
    }

    /// The day of the week a week starts on, as the days from 1 January
    /// 1970 to the first day of a week before it, so that the `index`-th
    /// week starts on `7 * index` plus this. The weekday 1 January 1970
    /// was is `calendar`'s, so that no week here counts from a day of its
    /// own.
    fn week_offset(&self) -> i64 {
        self.filter
            .week_start
            .saturating_sub(calendar::weekday(0))
            .rem_euclid(7)
    }

    /// The index of the period that holds the day `day`.
    fn index_of(&self, day: i64) -> i64 {
        let (year, month, _) = calendar::civil(day);
        match self.rule.frequency() {
            Frequency::Yearly => year,
            Frequency::Monthly => year
                .saturating_mul(12)
                .saturating_add(month.saturating_sub(1)),
            Frequency::Weekly => day.saturating_sub(self.week_offset()).div_euclid(7),
            _ => day,
        }
    }

    /// How many times each period of a rule of days, weeks, months or
    /// years holds, of `times` times of day, where every one holds as many:
    /// its days by its times of day, those `BYSETPOS` takes of them where it
    /// names any.
    fn each_period(&self, times: usize) -> Option<u64> {
        let days = self.filter.days_of_each()?;
        let places = Places::new(self.rule.positions(), days.saturating_mul(times));
        u64::try_from(places.len()).ok()
    }

    /// The walk of a rule of days, weeks, months or years: period by
    /// period, the days of each with its times of day, `BYSETPOS` picking
    /// out of them by place.
    fn periods(&mut self) {
        let rule = self.rule;
        let Some(times) = self.times_of_day() else {
            return;
        };
        let interval = i64::from(self.rule.interval());
        let first = self.index_of(self.start_day);
        // The periods the rule takes from the start's to the one at or
        // before the earliest time that matters.
        let ahead = self.ends.from.map_or(0, |from| {
            self.index_of(from.div_euclid(DAY))
                .saturating_sub(first)
                .div_euclid(interval)
                .max(0)
        });
        let mut index = if self.rule.count().is_some() {
            first
        } else {
            first.saturating_add(ahead.saturating_mul(interval))
        };
        loop {
            let (first_day, length) = self.period(index);
            let shape = self.passed_shape(first_day, length);
            if let Some(days) = shape.and_then(|shape| self.shapes.get(&shape).copied()) {
                // Counted as the period of its shape that was examined, in
                // one step, as the last time it names is before the window.
                if self.stops_before(first_day, length, 1) {
                    return;
                }
                let held = Places::new(rule.positions(), days.saturating_mul(times.len())).len();
                self.counted = self
                    .counted
                    .saturating_add(u64::try_from(held).unwrap_or(u64::MAX));
                if rule
                    .count()
                    .is_some_and(|count| self.counted >= u64::from(count))
                {
                    return;
                }
                index = index.saturating_add(interval);
                continue;
            }
            if self.stops_before(first_day, length, length) {
                return;
            }
            let days = self.days(first_day, length);
            if let Some(shape) = shape {
                self.shapes.insert(shape, days.len());
            }
            let grid = Grid {
                units: &days,
                base: 0,
                seconds: DAY,
                within: &times,
            };
            let places = Places::new(rule.positions(), grid.len());
            if self.offer_places(&grid, &places) {
                return;
            }
            if index == first
                && ahead > 1
                && let Some(each) = self.each_period(times.len())
            {
                // The periods between the start's and the one `ahead` on
                // are after the start and before the earliest time that
                // matters, and each holds `each` times: they are counted
                // toward the `COUNT`, not taken.
                let passed = u64::try_from(ahead.saturating_sub(1)).unwrap_or(u64::MAX);
                self.counted = self.counted.saturating_add(passed.saturating_mul(each));
                if rule
                    .count()
                    .is_some_and(|count| self.counted >= u64::from(count))
                {
                    return;
                }
                index = first.saturating_add(ahead.saturating_mul(interval));
            } else {
                index = index.saturating_add(interval);
            }
        }
    }

    /// The periods of a day a rule of hours, minutes or seconds names, by
    /// their place in the day, in order, and the times within a period it
    /// takes, as seconds from the period's start, `BYSETPOS` applied;
    /// nothing where the budget cannot lay them out.
    fn day_periods(&mut self, unit: i64) -> Option<(Vec<i64>, Vec<i64>)> {
        let start = self.start.rem_euclid(DAY);
        let every = |to: i64| 0..to;
        let hours = or_else(self.rule.hours(), every(24));
        let minutes = if unit <= 60 {
            or_else(self.rule.minutes(), every(60))
        } else {
            or_else(self.rule.minutes(), [start.rem_euclid(3600).div_euclid(60)])
        };
        let seconds = if unit == 1 {
            or_else(self.rule.seconds(), every(60))
        } else {
            or_else(self.rule.seconds(), [start.rem_euclid(60)])
        };
        if !self.lays_out(&hours, &minutes, &seconds) {
            return None;
        }
        // The periods of a day the rule names, by their place in the day,
        // and the times within one, as seconds from its start.
        let mut periods = Vec::new();
        let mut within = Vec::new();
        for hour in &hours {
            for minute in &minutes {
                for second in &seconds {
                    let at = hour
                        .saturating_mul(3600)
                        .saturating_add(minute.saturating_mul(60))
                        .saturating_add(*second);
                    periods.push(at.div_euclid(unit));
                    if *hour == hours.first().copied().unwrap_or(0) {
                        within.push(at.rem_euclid(unit));
                    }
                }
            }
        }
        periods.dedup();
        within.sort_unstable();
        within.dedup();
        let positions = self.rule.positions();
        if positions.is_empty() {
            return Some((periods, within));
        }
        let picked = positioned(positions, within.len())
            .into_iter()
            .filter_map(|place| within.get(place).copied())
            .collect();
        Some((periods, picked))
    }

    /// The walk of a rule of hours, minutes or seconds: day by day, each day
    /// that passes the `BY` parts about days, its periods those whose place
    /// counts a whole number of intervals from the start's, `BYSETPOS`
    /// picking out of each period's times.
    fn within_days(&mut self) {
        let unit: i64 = match self.rule.frequency() {
            Frequency::Secondly => 1,
            Frequency::Minutely => 60,
            _ => 3600,
        };
        let per_day = DAY.div_euclid(unit);
        let Some((periods, picked)) = self.day_periods(unit) else {
            return;
        };
        let interval = i64::from(self.rule.interval());
        let first_place = self.start.div_euclid(unit);
        // The periods of a day by their remainder over the interval, so that
        // a day's are found at once: a period counts a whole number of
        // intervals from the start's where its remainder is the one the day
        // asks for. An interval longer than a day leaves a day one place at
        // most, which is looked for alone.
        let buckets: Option<Vec<Vec<i64>>> = (interval <= per_day).then(|| {
            let mut buckets = vec![Vec::new(); usize::try_from(interval).unwrap_or(0)];
            for period in &periods {
                let remainder = usize::try_from(period.rem_euclid(interval)).unwrap_or(0);
                if let Some(bucket) = buckets.get_mut(remainder) {
                    bucket.push(*period);
                }
            }
            buckets
        });
        let mut day = self.start_day;
        if let (None, Some(from)) = (self.rule.count(), self.ends.from) {
            day = day.max(from.div_euclid(DAY));
        }
        loop {
            let day_place = day.saturating_mul(per_day);
            let wanted = first_place.saturating_sub(day_place).rem_euclid(interval);
            if wanted >= per_day {
                // A day that holds no place that counts is not examined: on
                // to the day of the next.
                day = day_place.saturating_add(wanted).div_euclid(per_day);
                continue;
            }
            if self.stops_before(day, 1, 1) {
                return;
            }
            if self.filter.passes(day) {
                let aligned: &[i64] = match &buckets {
                    Some(buckets) => usize::try_from(wanted)
                        .ok()
                        .and_then(|wanted| buckets.get(wanted))
                        .map_or(&[], Vec::as_slice),
                    None if periods.binary_search(&wanted).is_ok() => std::slice::from_ref(&wanted),
                    None => &[],
                };
                let grid = Grid {
                    units: aligned,
                    base: day_place,
                    seconds: unit,
                    within: &picked,
                };
                if self.offer_places(&grid, &Places::Every(grid.len())) {
                    return;
                }
            }
            day = day.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests;
