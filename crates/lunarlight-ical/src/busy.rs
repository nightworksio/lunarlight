//! Busy times: the stretches a calendar's events take, within a window, as
//! a booking page reads them before it offers a time.

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::error::{Error, Kind};
use crate::event::{Status, Transparency};
use crate::expand::{Window, expand, whole};
use crate::tree::Component;

/// What a stretch of time is, as `FBTYPE` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BusyType {
    /// `FREE`: nothing is in it.
    Free,
    /// `BUSY`: something is in it.
    Busy,
    /// `BUSY-UNAVAILABLE`: it cannot be booked, such as outside working
    /// hours.
    BusyUnavailable,
    /// `BUSY-TENTATIVE`: something may be in it.
    BusyTentative,
}

impl BusyType {
    /// Every type, in the order RFC 5545 lists them, which is the order
    /// stretches that start at once are answered in.
    pub const ALL: [Self; 4] = [
        Self::Free,
        Self::Busy,
        Self::BusyUnavailable,
        Self::BusyTentative,
    ];

    /// The word RFC 5545 writes it as, in upper case.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Free => "FREE",
            Self::Busy => "BUSY",
            Self::BusyUnavailable => "BUSY-UNAVAILABLE",
            Self::BusyTentative => "BUSY-TENTATIVE",
        }
    }

    /// The type `word` names, in any case; `BUSY` for a word it does not
    /// know, as RFC 5545 asks a reader to take one.
    #[must_use]
    pub fn from_word(word: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|each| each.word().eq_ignore_ascii_case(word))
            .unwrap_or(Self::Busy)
    }

    /// Its place in [`ALL`](Self::ALL).
    const fn rank(self) -> u8 {
        match self {
            Self::Free => 0,
            Self::Busy => 1,
            Self::BusyUnavailable => 2,
            Self::BusyTentative => 3,
        }
    }
}

/// A stretch of time of one type, from an instant up to but not including
/// another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BusyPeriod {
    kind: BusyType,
    from: Timestamp,
    until: Timestamp,
}

impl BusyPeriod {
    /// The stretch of type `kind` from `from` up to `until`.
    #[must_use]
    pub const fn new(kind: BusyType, from: Timestamp, until: Timestamp) -> Self {
        Self { kind, from, until }
    }

    /// What it is.
    #[must_use]
    pub const fn kind(&self) -> BusyType {
        self.kind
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
}

/// `periods` as one list without overlaps: of each type, two that overlap
/// or touch become one, and one that takes no time is left out, so a long
/// list of meetings back to back stays short. Sorted by where they start,
/// those that start at once in the order of [`BusyType::ALL`].
pub(crate) fn merged(mut periods: Vec<BusyPeriod>) -> Vec<BusyPeriod> {
    periods.retain(|period| period.until > period.from);
    periods.sort_by_key(|period| (period.kind.rank(), period.from));
    let mut out: Vec<BusyPeriod> = Vec::new();
    for period in periods {
        match out.last_mut() {
            Some(last) if last.kind == period.kind && period.from <= last.until => {
                last.until = last.until.max(period.until);
            }
            _ => out.push(period),
        }
    }
    out.sort_by_key(|period| (period.from, period.kind.rank()));
    out
}

/// The stretches a calendar's events take within a window, and whether a
/// bound of work cut the answer short.
///
/// A time that is taken is never called free in silence. An event that
/// cannot be read, a stranger's invitation among them, takes a time nobody
/// knows, so [`periods`](Self::periods) refuses where one is passed over, and
/// a caller that offers the rest all the same asks for what is taken
/// [`at_least`](Self::at_least).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Busy {
    periods: Vec<BusyPeriod>,
    unread: Vec<Error>,
    cut_short: bool,
}

impl Busy {
    /// Every stretch, `BUSY` or `BUSY-TENTATIVE`, in the order they start,
    /// those of one type merged where they overlap or touch: all of them, so
    /// that what is in none of them is free.
    ///
    /// # Errors
    ///
    /// Where one may be missing: why the first event of the file that cannot
    /// be read is not, or [`Kind::CutShort`] where a bound of work was met.
    pub fn periods(&self) -> Result<&[BusyPeriod], Error> {
        whole(&self.unread)?;
        if self.cut_short {
            return Err(Error::whole(Kind::CutShort));
        }
        Ok(&self.periods)
    }

    /// Every stretch known to be taken, as [`periods`](Self::periods) lists
    /// them, whatever is missing. Where [`unread`](Self::unread) has any, or
    /// it is [`cut_short`](Self::cut_short), a time in none of them may be
    /// taken too, and is not to be called free without saying so.
    #[must_use]
    pub fn at_least(&self) -> &[BusyPeriod] {
        &self.periods
    }

    /// Why each event that is passed over cannot be read, and on which line,
    /// in the order of the file. Nobody knows what time it takes.
    #[must_use]
    pub fn unread(&self) -> &[Error] {
        &self.unread
    }

    /// Whether the expansion of the events was cut short, so that there
    /// may be more.
    #[must_use]
    pub const fn cut_short(&self) -> bool {
        self.cut_short
    }
}

/// The stretches the events `calendar` holds take within `window`.
///
/// An event takes its time unless it says it is `TRANSPARENT`, as RFC 5545
/// has `OPAQUE` the default for every event, a day's included; one that is
/// `CANCELLED` takes none, and one that is `TENTATIVE` may. Each time is cut
/// to the window, and one that takes no time is left out.
pub(crate) fn busy(
    calendar: &Component,
    window: &Window,
    lookup: &dyn Fn(&str) -> Option<TimeZone>,
) -> Busy {
    let expansion = expand(calendar, window, lookup);
    let mut periods = Vec::new();
    for occurrence in expansion.occurrences() {
        let event = occurrence.event();
        if event.transparency() == Some(Transparency::Transparent) {
            continue;
        }
        let kind = match event.status() {
            Some(Status::Cancelled) => continue,
            Some(Status::Tentative) => BusyType::BusyTentative,
            Some(Status::Confirmed) | None => BusyType::Busy,
        };
        periods.push(BusyPeriod::new(
            kind,
            occurrence.starts().max(window.from()),
            occurrence.ends().min(window.until()),
        ));
    }
    Busy {
        periods: merged(periods),
        unread: expansion.unread().to_vec(),
        cut_short: expansion.cut_short(),
    }
}

#[cfg(test)]
mod tests;
