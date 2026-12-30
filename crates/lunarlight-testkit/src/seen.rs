//! Deliveries remembered in memory.

use std::collections::BTreeMap;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_webhook::{Seen, SeenError};

use crate::awaited::awaited;
use crate::held::Held;
use crate::time::StoppedClock;

/// A [`Seen`] in memory, which forgets a delivery once its clock is past the time
/// it was to be remembered until, or once it is released.
///
/// A delivery that is new keeps the time it came with, as a row does that a unique
/// key refuses to write again.
#[derive(Debug, Default)]
pub struct FakeSeen {
    clock: StoppedClock,
    held: Held<Deliveries>,
}

#[derive(Default)]
struct Deliveries {
    fails: Option<SeenError>,
    until: BTreeMap<String, Timestamp>,
}

impl FakeSeen {
    /// A store that has seen nothing, at the time of `clock`.
    #[must_use]
    pub fn new(clock: &StoppedClock) -> Self {
        Self {
            clock: clock.clone(),
            held: Held::default(),
        }
    }

    /// Fails the next call with `error`, with nothing remembered.
    pub fn fail_next(&self, error: SeenError) {
        self.held.lock().fails = Some(error);
    }

    fn remember(&self, id: &str, until: Timestamp) -> Result<bool, SeenError> {
        let mut held = self.held.lock();
        if let Some(error) = held.fails.take() {
            return Err(error);
        }
        let now = self.clock.now();
        held.until.retain(|_, until| *until >= now);
        let new = !held.until.contains_key(id);
        held.until.entry(id.to_owned()).or_insert(until);
        Ok(new)
    }

    fn forget(&self, id: &str) -> Result<(), SeenError> {
        let mut held = self.held.lock();
        if let Some(error) = held.fails.take() {
            return Err(error);
        }
        held.until.remove(id);
        Ok(())
    }
}

impl Seen for FakeSeen {
    async fn insert(&self, id: &str, until: Timestamp) -> Result<bool, SeenError> {
        awaited(|| self.remember(id, until)).await
    }

    async fn release(&self, id: &str) -> Result<(), SeenError> {
        awaited(|| self.forget(id)).await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::testing::finished;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_delivery_is_new_once_for_as_long_as_it_is_remembered() {
        let clock = StoppedClock::default();
        let seen = FakeSeen::new(&clock);
        let insert = |id: &str, seconds: i64| {
            let until = Timestamp::from_second(seconds).unwrap();
            finished(seen.insert(id, until))
        };
        assert_eq!(insert("one", 2), Ok(true));
        assert_eq!(insert("one", 9), Ok(false));
        assert_eq!(insert("other", 9), Ok(true));
        clock.advance(2 * SECOND);
        assert_eq!(insert("one", 9), Ok(false), "its last second is included");
        clock.advance(SECOND);
        assert_eq!(insert("one", 9), Ok(true));
        assert_eq!(insert("other", 9), Ok(false));
    }

    #[test]
    fn a_delivery_released_is_new_again_and_the_others_are_not() {
        let seen = FakeSeen::default();
        let insert = |id: &str| finished(seen.insert(id, Timestamp::MAX));
        assert_eq!(insert("one"), Ok(true));
        assert_eq!(insert("other"), Ok(true));
        assert_eq!(finished(seen.release("one")), Ok(()));
        assert_eq!(finished(seen.release("never")), Ok(()));
        assert_eq!(insert("one"), Ok(true));
        assert_eq!(insert("one"), Ok(false));
        assert_eq!(insert("other"), Ok(false));
    }

    #[test]
    fn a_release_that_is_told_to_fail_forgets_nothing() {
        let seen = FakeSeen::default();
        assert_eq!(finished(seen.insert("one", Timestamp::MAX)), Ok(true));
        seen.fail_next(SeenError::new("it is gone"));
        assert_eq!(
            finished(seen.release("one")),
            Err(SeenError::new("it is gone"))
        );
        assert_eq!(finished(seen.insert("one", Timestamp::MAX)), Ok(false));
    }

    #[test]
    fn a_call_that_is_told_to_fail_remembers_nothing() {
        let seen = FakeSeen::default();
        let insert = || finished(seen.insert("one", Timestamp::MAX));
        seen.fail_next(SeenError::new("it is full"));
        assert_eq!(insert(), Err(SeenError::new("it is full")));
        assert_eq!(insert(), Ok(true));
        drop(seen.insert("other", Timestamp::MAX));
        assert_eq!(finished(seen.insert("other", Timestamp::MAX)), Ok(true));
    }
}
