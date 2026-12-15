//! A fixed window: so many requests in each window of a set length, as a
//! plain value a store can hold.

use std::time::Duration;

use jiff::Timestamp;
use serde_json::Value;

use super::Judged;
use crate::records::{Record, Unfit};

/// How many requests go in each window of time: `holds` in each window
/// `length` long.
///
/// A window and not a bucket where a caller counts by the window it names:
/// so many sign-ins a minute, so many messages an hour, a count that starts
/// over at each window's start and says once a window that it ran out.
/// The windows start at whole multiples of `length` since 1970, so every
/// isolate that reads the one clock draws the same windows.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_store::Window;
///
/// // Five in each minute.
/// let window = Window::of(Duration::from_secs(60)).holds(5);
/// assert_eq!((window.length, window.holds), (Duration::from_secs(60), 5));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Window {
    /// How long each window is. None at all limits nothing.
    pub length: Duration,
    /// How many requests each window holds. None is taken as one: a window
    /// that holds nothing would let nothing through, and a budget of no
    /// requests is how to say that.
    pub holds: u32,
}

impl Window {
    /// One request in each window `length` long.
    #[must_use]
    pub const fn of(length: Duration) -> Self {
        Self { length, holds: 1 }
    }

    /// The same windows, each holding `holds` requests.
    #[must_use]
    pub const fn holds(self, holds: u32) -> Self {
        Self { holds, ..self }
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
}

/// What one subject's window holds, kept at its key: when it started, how
/// many requests it let through, and whether it refused one yet.
///
/// It is kept as `{ "start_ms", "count", "refused" }`, an object of those
/// three alone, so a store's value says the same in every language that
/// reads it. One that was never written is a window that let nothing
/// through and refused nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tally {
    /// When its window started, in milliseconds since 1970.
    pub(super) start: u64,
    /// How many requests it let through.
    pub(super) count: u32,
    /// Whether it refused one: the refusal it marked was the first.
    pub(super) refused: bool,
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
        // The parser's own words may quote what it read, which may be what
        // another program keeps at the key; they are not passed on.
        let unfit = || Unfit::new(UNTALLIED);
        let Ok(Value::Object(kept)) = serde_json::from_slice::<Value>(bytes) else {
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
/// A tally of a window before the one `now` falls in is of a window that
/// ended, and counts nothing. One of a window after it was written by an
/// isolate whose clock is ahead, and is judged as it is: a window that
/// ends later and holds what that isolate counted, so an isolate whose clock
/// is behind lets nothing through faster than the one ahead of it does.
///
/// A cost of more than a window holds is never let through. A window of no
/// length limits nothing, and counts nothing.
pub(super) fn judge(held: Option<Tally>, window: Window, now: Timestamp, cost: u32) -> Judging {
    let now = u64::try_from(now.as_millisecond()).unwrap_or(0);
    let length = window.length_ms();
    let holds = window.held();
    let current = Window::start(length, now);
    let before = match held {
        Some(tally) if tally.start >= current => tally,
        _ => Tally {
            start: current,
            count: 0,
            refused: false,
        },
    };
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

/// Whether the window of `held` ended by `now`, where its length is
/// `window`'s: what it holds counts for nothing then, and is kept for
/// nothing.
pub(super) fn ended(held: Tally, window: Window, now: Timestamp) -> bool {
    let now = u64::try_from(now.as_millisecond()).unwrap_or(0);
    held.start.saturating_add(window.length_ms()) <= now
}

#[cfg(test)]
mod tests;
