//! The instant a wait ends at, and the wait until one.
//!
//! A component that waits holds the instant its wait is over, a deadline,
//! and not how long is left: the time goes on between its calls, and what
//! is left is told anew from the clock each time it waits.

use std::future::pending;
use std::time::Duration;

use jiff::Timestamp;

use crate::{Clock, Timer};

/// The instant `wait` after `now`, or the last instant there is where that
/// is past it.
///
/// A wait a caller configures may be as long as a `Duration` holds, which
/// is far past the last instant: a deadline that cannot be told is the last
/// one, and never an overflow.
#[must_use]
pub fn later(now: Timestamp, wait: Duration) -> Timestamp {
    now.checked_add(wait).unwrap_or(Timestamp::MAX)
}

/// Done once `deadline` comes, and never where there is none.
///
/// What is left until the deadline is read from `clock` once, and `timer`
/// waits that long: a deadline that has passed is a wait of no time. With
/// no deadline it is never done, so a caller that waits for whichever of
/// several things comes first writes the time as one of them either way.
pub async fn wait_until<C: Clock, T: Timer>(deadline: Option<Timestamp>, clock: &C, timer: &T) {
    let Some(deadline) = deadline else {
        return pending().await;
    };
    let left = deadline.duration_since(clock.now());
    timer
        .sleep(Duration::try_from(left).unwrap_or(Duration::ZERO))
        .await;
}

#[cfg(test)]
mod tests {
    use std::task::Poll;

    use lunarlight_port::poll_once;
    use lunarlight_testkit::sendable;

    use super::*;
    use crate::testing::Noted;

    /// A clock that stands at a second.
    struct At(i64);

    impl Clock for At {
        fn now(&self) -> Timestamp {
            Timestamp::from_second(self.0).unwrap()
        }
    }

    #[test]
    fn a_wait_past_the_last_instant_ends_there() {
        let now = Timestamp::UNIX_EPOCH;
        assert_eq!(
            later(now, Duration::from_secs(1)),
            Timestamp::from_second(1).unwrap()
        );
        assert_eq!(later(now, Duration::ZERO), now);
        assert_eq!(later(now, Duration::MAX), Timestamp::MAX);
        assert_eq!(
            later(Timestamp::MAX, Duration::from_nanos(1)),
            Timestamp::MAX
        );
    }

    #[test]
    fn a_deadline_is_waited_for_as_long_as_the_clock_says_is_left() {
        let (clock, timer) = (At(5), Noted::default());
        let deadline = Some(Timestamp::from_second(7).unwrap());
        assert_eq!(
            poll_once(wait_until(deadline, &clock, &timer)),
            Poll::Ready(())
        );
        assert_eq!(timer.asked(), [Duration::from_secs(2)]);
    }

    #[test]
    fn a_deadline_that_has_passed_is_a_wait_of_no_time() {
        let (clock, timer) = (At(5), Noted::default());
        let deadline = Some(Timestamp::from_second(3).unwrap());
        assert_eq!(
            poll_once(wait_until(deadline, &clock, &timer)),
            Poll::Ready(())
        );
        let now = Some(clock.now());
        assert_eq!(poll_once(wait_until(now, &clock, &timer)), Poll::Ready(()));
        assert_eq!(timer.asked(), [Duration::ZERO, Duration::ZERO]);
    }

    #[test]
    fn no_deadline_is_never_waited_out_and_asks_the_timer_for_nothing() {
        let (clock, timer) = (At(5), Noted::default());
        assert_eq!(poll_once(wait_until(None, &clock, &timer)), Poll::Pending);
        assert_eq!(timer.asked(), Vec::<Duration>::new());
    }

    #[test]
    fn the_wait_is_a_future_another_thread_may_take() {
        let (clock, timer) = (At(5), Noted::default());
        let deadline = Some(Timestamp::from_second(6).unwrap());
        let wait = sendable(wait_until(deadline, &clock, &timer));
        assert_eq!(poll_once(wait), Poll::Ready(()));
    }
}
