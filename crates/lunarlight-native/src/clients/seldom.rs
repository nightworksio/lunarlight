//! A line that comes up again and again, due once in a while.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// How often a line that comes up again and again is due, for a log that
/// whoever makes it come up could otherwise fill: at once the first time,
/// and then once in [`EVERY`](Self::EVERY) at most.
#[derive(Debug, Default)]
pub struct Seldom(Mutex<Unsaid>);

/// What came up since the line was last due.
#[derive(Debug, Default)]
struct Unsaid {
    /// When it was due, where it was.
    last: Option<Duration>,
    /// How many times it came up since.
    count: u64,
}

impl Seldom {
    /// How long after a line was due the next one is.
    pub const EVERY: Duration = Duration::from_mins(1);

    /// Counts one more time it came up, and answers how many a line written
    /// at this moment stands for, this one among them, where one is due.
    ///
    /// `now` is how long ago some moment was, the same one at every call,
    /// such as when the process began. A `now` before the last one is no time
    /// passed.
    pub fn due(&self, now: Duration) -> Option<u64> {
        let mut unsaid = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        unsaid.count = unsaid.count.saturating_add(1);
        if unsaid
            .last
            .is_some_and(|last| now.saturating_sub(last) < Self::EVERY)
        {
            return None;
        }
        unsaid.last = Some(now);
        Some(std::mem::take(&mut unsaid.count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_due_at_once_and_then_once_a_minute_with_how_often_it_came_up() {
        let seldom = Seldom::default();
        let began = Duration::from_hours(1);
        assert_eq!(seldom.due(began), Some(1));
        assert_eq!(seldom.due(began), None);
        assert_eq!(seldom.due(began + Duration::from_millis(59_999)), None);
        let next = began + Seldom::EVERY;
        assert_eq!(seldom.due(next), Some(3));
        assert_eq!(seldom.due(next), None);
        assert_eq!(seldom.due(began), None, "a time before is no time passed");
        assert_eq!(seldom.due(next + Seldom::EVERY), Some(3));
    }
}
