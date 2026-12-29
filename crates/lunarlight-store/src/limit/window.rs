//! A fixed window: so many requests in each window of a set length, as a
//! plain value a store can hold.

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_backoff::{at_ms, instant_ms};
use lunarlight_json::strict::{self, Mark};
use serde_json::Value;

use super::Judged;
use crate::records::{Record, Unfit};

/// How many requests go in each window of time: `holds` in each window
/// `length` long, each starting where [`starts`](Self::starts) says.
///
/// A window and not a bucket where a caller counts by the window it names:
/// so many sign-ins a minute, so many messages an hour, a count that starts
/// over at each window's start and says once a window that it ran out.
/// By default the windows start at whole multiples of `length` since 1970,
/// so every isolate that reads the one clock draws the same windows; a
/// caller whose windows start at a subject's first request says so
/// ([`Starts::AtFirst`]).
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_store::{Starts, Window};
///
/// // Five in each minute.
/// let window = Window::of(Duration::from_secs(60)).holds(5);
/// assert_eq!((window.length, window.holds), (Duration::from_secs(60), 5));
/// assert_eq!(window.starts, Starts::Aligned);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Window {
    /// How long each window is. None at all limits nothing.
    pub length: Duration,
    /// How many requests each window holds. None is taken as one: a window
    /// that holds nothing would let nothing through, and a budget of no
    /// requests is how to say that.
    pub holds: u32,
    /// Where each window starts.
    pub starts: Starts,
}

/// Where a [`Window`] starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Starts {
    /// At a whole multiple of its length since 1970, whoever asks: every
    /// isolate that reads the one clock draws the same windows, and a
    /// window's end is the same for every subject.
    #[default]
    Aligned,
    /// At the first request after the subject's last window ended: a
    /// subject that was quiet has its whole window from the request that
    /// opens it, and no window starts until it asks.
    AtFirst,
}

impl Window {
    /// One request in each window `length` long, the windows starting at
    /// whole multiples of it since 1970.
    #[must_use]
    pub const fn of(length: Duration) -> Self {
        Self {
            length,
            holds: 1,
            starts: Starts::Aligned,
        }
    }

    /// The same windows, each holding `holds` requests.
    #[must_use]
    pub const fn holds(self, holds: u32) -> Self {
        Self { holds, ..self }
    }

    /// The same windows, each starting where `starts` says.
    #[must_use]
    pub const fn starting(self, starts: Starts) -> Self {
        Self { starts, ..self }
    }

    /// How many requests a window holds, none being one.
    pub(super) const fn held(self) -> u32 {
        if self.holds == 0 { 1 } else { self.holds }
    }

    /// The length in whole milliseconds, rounded up, so a window never
    /// lets through more than it says: one shorter than a millisecond, but
    /// not none, is a millisecond.
    pub(super) fn length_ms(self) -> u64 {
        u64::try_from(self.length.as_nanos().div_ceil(1_000_000)).unwrap_or(u64::MAX)
    }

    /// When the window `now` falls in starts, in milliseconds since 1970,
    /// where its length is `length` milliseconds and not none.
    fn start(length: u64, now: u64) -> u64 {
        now.checked_rem(length)
            .map_or(now, |into| now.saturating_sub(into))
    }

    /// When a window opened by a request at `now` starts, in milliseconds
    /// since 1970.
    fn opened(self, now: u64) -> u64 {
        match self.starts {
            Starts::Aligned => Self::start(self.length_ms(), now),
            Starts::AtFirst => now,
        }
    }
}

/// What one subject's window holds: when it started, how many requests it
/// let through, and whether it refused one yet.
///
/// A [`Limiter`](crate::Limiter) keeps one at a key of its store. A caller
/// that keeps its own, in a record of its own written with
/// compare-and-set, steps it with [`take`](Self::take) and writes it back
/// where it changed, as the limiter does: of the isolates that take the
/// window's last request at once, the one whose write lands goes, and of
/// those refused at once, the one whose write lands is told it was the
/// first.
///
/// A limiter keeps it as `{ "start_ms", "count", "refused" }`, an object of
/// those three alone, so a store's value says the same in every language
/// that reads it.
///
/// ```
/// use std::time::Duration;
///
/// use jiff::{SignedDuration, Timestamp};
/// use lunarlight_store::{Starts, Tally, Window};
///
/// let window = Window::of(Duration::from_secs(60)).holds(2).starting(Starts::AtFirst);
/// let now = Timestamp::from_second(1_800_000_030).unwrap();
/// let mut tally = Tally::NONE;
/// assert!(tally.take(window, now, 1).admitted());
/// assert_eq!((tally.start(), tally.count()), (now, 1));
/// assert!(tally.take(window, now, 1).admitted());
/// let refused = tally.take(window, now, 1);
/// assert!(!refused.admitted() && refused.first());
/// assert_eq!(refused.wait(), Some(Duration::from_secs(60)));
/// let kept = tally;
/// assert!(!tally.take(window, now, 1).first());
/// assert_eq!(tally, kept, "nothing changed, so nothing is written");
/// let later = now + SignedDuration::from_secs(60);
/// assert!(tally.take(window, later, 1).admitted());
/// assert_eq!((tally.start(), tally.count(), tally.refused()), (later, 1, false));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Tally {
    /// When its window started, in milliseconds since 1970.
    pub(super) start: u64,
    /// How many requests it let through.
    pub(super) count: u32,
    /// Whether it refused one: the refusal it marked was the first.
    pub(super) refused: bool,
}

impl Tally {
    /// The tally of a window never written: it let nothing through and
    /// refused nothing, and the next request opens a window.
    pub const NONE: Self = Self {
        start: 0,
        count: 0,
        refused: false,
    };

    /// The tally a caller kept: of the window that started at `start`,
    /// having let `count` requests through and, where `refused`, refused
    /// one. An instant before 1970 is taken as 1970.
    #[must_use]
    pub fn new(start: Timestamp, count: u32, refused: bool) -> Self {
        Self {
            start: instant_ms(start),
            count,
            refused,
        }
    }

    /// When its window started. An instant past the last whole millisecond
    /// a timestamp holds is that millisecond, as a bucket's is;
    /// [`start_ms`](Self::start_ms) says it exactly.
    #[must_use]
    pub fn start(&self) -> Timestamp {
        at_ms(self.start)
    }

    /// When its window started, in milliseconds since 1970, as a limiter
    /// keeps it.
    #[must_use]
    pub const fn start_ms(&self) -> u64 {
        self.start
    }

    /// How many requests its window let through.
    #[must_use]
    pub const fn count(&self) -> u32 {
        self.count
    }

    /// Whether its window refused a request yet.
    #[must_use]
    pub const fn refused(&self) -> bool {
        self.refused
    }

    /// Holds a request of `cost` at `now` to `window`, and says what came
    /// of it.
    ///
    /// Where the window the tally is of ended, the request opens the next,
    /// where [`Window::starts`] says. A request that goes is counted. One
    /// that is refused is marked where it is the window's first refusal,
    /// and the answer says so ([`Counted::first`]). Where nothing is
    /// counted or marked, the tally is left as it was, so a caller that
    /// writes it back only where it changed writes nothing for a refusal
    /// after the first.
    ///
    /// A tally of a window that starts after `now` was written by an
    /// isolate whose clock is ahead, and is judged as it is, so an isolate
    /// whose clock is behind lets nothing through faster than the one
    /// ahead of it. A cost of more than a window holds is never let
    /// through. A window of no length limits nothing, and counts nothing.
    pub fn take(&mut self, window: Window, now: Timestamp, cost: u32) -> Counted {
        let Judging {
            judged,
            before,
            after,
        } = judge(Some(*self), window, now, cost);
        let first = !judged.admitted && !before.refused;
        if first {
            *self = Self {
                refused: true,
                ..before
            };
        } else if after != before {
            *self = after;
        }
        Counted { judged, first }
    }

    /// What [`take`](Self::take) would answer at `now`, leaving the tally
    /// as it is.
    #[must_use]
    pub fn peek(&self, window: Window, now: Timestamp, cost: u32) -> Counted {
        let mut tally = *self;
        tally.take(window, now, cost)
    }

    /// Whether its window, `window` long, ended by `now`: what it holds
    /// counts for nothing then, and is kept for nothing.
    #[must_use]
    pub fn ended(&self, window: Window, now: Timestamp) -> bool {
        self.start.saturating_add(window.length_ms()) <= instant_ms(now)
    }
}

/// What holding a request to a [`Tally`] came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Counted {
    judged: Judged,
    first: bool,
}

impl Counted {
    /// Whether the request may go.
    #[must_use]
    pub const fn admitted(&self) -> bool {
        self.judged.admitted
    }

    /// How many requests of a cost of one the window holds after this one.
    #[must_use]
    pub const fn remaining(&self) -> u32 {
        self.judged.remaining
    }

    /// How long until the request would go, where it was refused: none
    /// where it went, and `None` where it never will, because it costs more
    /// than a window holds.
    #[must_use]
    pub const fn wait(&self) -> Option<Duration> {
        self.judged.wait
    }

    /// How long until the window holds all it holds again: until it ends,
    /// where it counted any.
    #[must_use]
    pub const fn full_in(&self) -> Duration {
        self.judged.full_in
    }

    /// Whether this is a refusal that is the first its window refused, so
    /// a caller that logs refusals logs this one and not the rest of the
    /// window. A request that went is never the first refusal.
    #[must_use]
    pub const fn first(&self) -> bool {
        self.first
    }
}

/// Why bytes are not a tally, in words that quote none of them.
pub(super) const UNTALLIED: &str =
    "not a window as it is kept, an object of its start_ms, count and refused alone";

impl Record for Tally {
    fn to_bytes(&self) -> Result<Vec<u8>, Unfit> {
        // Written by hand, in the order the doc names, so every language
        // writes the same bytes: two numbers and a boolean need no escaping.
        Ok(format!(
            r#"{{"start_ms":{},"count":{},"refused":{}}}"#,
            self.start, self.count, self.refused
        )
        .into_bytes())
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, Unfit> {
        // Read as a bucket is, by `json`'s reader of a stranger's text, so a
        // member written twice is refused. The parser's own words may quote
        // what it read, which may be what another program keeps at the key;
        // they are not passed on.
        let unfit = || Unfit::new(UNTALLIED);
        let text = std::str::from_utf8(bytes).map_err(|_| unfit())?;
        let within = lunarlight_json::Limits::new().bytes(bytes.len());
        let Ok(Value::Object(kept)) = strict::unique(text, within, Mark::Refused) else {
            return Err(unfit());
        };
        if kept.len() != 3 {
            return Err(unfit());
        }
        let start = kept
            .get("start_ms")
            .and_then(Value::as_u64)
            .ok_or_else(unfit)?;
        let count = kept
            .get("count")
            .and_then(Value::as_u64)
            .and_then(|count| u32::try_from(count).ok())
            .ok_or_else(unfit)?;
        let refused = kept
            .get("refused")
            .and_then(Value::as_bool)
            .ok_or_else(unfit)?;
        Ok(Self {
            start,
            count,
            refused,
        })
    }
}

/// What a window that holds `held` comes to for a request of `cost` at
/// `now`: the answer, the tally it was judged by, and the tally after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Judging {
    pub(super) judged: Judged,
    /// The tally of the window the request falls in, as it was read.
    pub(super) before: Tally,
    /// The same tally with the request counted, where it went; else as it
    /// was read.
    pub(super) after: Tally,
}

/// Holds a request of `cost` at `now` to `window`, whose subject's tally is
/// `held`, and says what came of it.
///
/// A tally of a window that ended by `now` counts nothing, and the request
/// opens the next window where [`Window::starts`] says. One of a window
/// after `now` was written by an isolate whose clock is ahead, and is
/// judged as it is: a window that ends later and holds what that isolate
/// counted, so an isolate whose clock is behind lets nothing through
/// faster than the one ahead of it does.
///
/// A cost of more than a window holds is never let through. A window of no
/// length limits nothing, and counts nothing.
pub(super) fn judge(held: Option<Tally>, window: Window, now: Timestamp, cost: u32) -> Judging {
    let length = window.length_ms();
    let holds = window.held();
    let before = match held {
        Some(tally) if !tally.ended(window, now) => tally,
        _ => Tally {
            start: window.opened(instant_ms(now)),
            count: 0,
            refused: false,
        },
    };
    let now = instant_ms(now);
    if length == 0 {
        return Judging {
            judged: Judged {
                admitted: true,
                remaining: holds,
                wait: Some(Duration::ZERO),
                full_in: Duration::ZERO,
            },
            before,
            after: before,
        };
    }
    let left = Duration::from_millis(before.start.saturating_add(length).saturating_sub(now));
    // A window lowered under what a tally counted is short of all of it.
    let counted = before
        .count
        .checked_add(cost)
        .filter(|&counted| counted <= holds);
    let full_in = |count: u32| if count == 0 { Duration::ZERO } else { left };
    match counted {
        Some(count) => {
            let after = Tally { count, ..before };
            Judging {
                judged: Judged {
                    admitted: true,
                    remaining: holds.saturating_sub(count),
                    wait: Some(Duration::ZERO),
                    full_in: full_in(count),
                },
                before,
                after,
            }
        }
        None => Judging {
            judged: Judged {
                admitted: false,
                remaining: holds.saturating_sub(before.count),
                wait: (cost <= holds).then_some(left),
                full_in: full_in(before.count),
            },
            before,
            after: before,
        },
    }
}

/// The tally `held` with `cost` given back, where it is still of the
/// window that started at `start`: requests it let through that were never
/// served, because a limit after it refused them. A window that ended has
/// nothing to give back.
pub(super) fn give_back(held: Tally, start: u64, cost: u32) -> Option<Tally> {
    (held.start == start).then(|| Tally {
        count: held.count.saturating_sub(cost),
        ..held
    })
}

#[cfg(test)]
mod tests;
