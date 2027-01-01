//! The times of a period, found by their place.

use std::collections::BTreeMap;

/// The `periods` of a day by their remainder over `interval`, so that a
/// day's are found at once: a period counts a whole number of intervals
/// from the start's where its remainder is the one the day asks for. Each
/// period is a remainder of its own where the interval is as long as a day.
///
/// Only the remainders there are, are held: an interval is as long as a
/// rule says and a file holds many rules, so a list of every remainder
/// would be work that no walk counts.
pub(super) fn by_remainder(periods: &[i64], interval: i64) -> BTreeMap<i64, Vec<i64>> {
    let mut held: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for period in periods {
        held.entry(period.rem_euclid(interval))
            .or_default()
            .push(*period);
    }
    held
}

/// The times of a period: each of its days at each time of day, or each of
/// a day's hours, minutes or seconds at each time within one, in order. It
/// is held as the two lists, so that the time at a place, and the place of
/// the first time from a given one, are found without those before it.
pub(super) struct Grid<'g> {
    /// The days, or the places of the hours, minutes or seconds in their
    /// day, each sorted and once.
    pub(super) units: &'g [i64],
    /// What a unit's place is counted from: 0 for a day, else the place of
    /// its day's first unit, from 1970.
    pub(super) base: i64,
    /// The seconds of a unit.
    pub(super) seconds: i64,
    /// The times within a unit, as seconds from its start, each less than
    /// a unit, sorted and once.
    pub(super) within: &'g [i64],
}

impl Grid<'_> {
    /// How many times the period holds.
    pub(super) fn len(&self) -> usize {
        self.units.len().saturating_mul(self.within.len())
    }

    /// The start of the unit `unit`, as seconds from 1970 on the wall clock.
    pub(super) fn start_of(&self, unit: i64) -> i64 {
        self.base.saturating_add(unit).saturating_mul(self.seconds)
    }

    /// The time at `place`, as seconds from 1970 on the wall clock: the
    /// unit `place / within`, at the time within it `place % within`.
    pub(super) fn at(&self, place: usize) -> Option<i64> {
        let unit = self.units.get(place.checked_div(self.within.len())?)?;
        let within = self.within.get(place.checked_rem(self.within.len())?)?;
        Some(self.start_of(*unit).saturating_add(*within))
    }

    /// How many of its times are before `seconds`: those of each unit whose
    /// last time is, and those of the next unit that are. The times rise
    /// with their place, so each is a search.
    pub(super) fn before(&self, seconds: i64) -> usize {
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
