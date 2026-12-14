use std::future::{pending, ready};

use super::*;

/// A future that asks to be polled again `times` times, then answers how
/// many times it was polled.
struct Yielding {
    times: u32,
    polled: u32,
}

impl Future for Yielding {
    type Output = u32;

    fn poll(mut self: std::pin::Pin<&mut Self>, context: &mut Context<'_>) -> Poll<u32> {
        self.polled = self.polled.saturating_add(1);
        if self.polled > self.times {
            return Poll::Ready(self.polled);
        }
        context.waker().wake_by_ref();
        Poll::Pending
    }
}

/// A future that wakes a clone of its waker, by value, before it waits.
struct WakesByValue(bool);

impl Future for WakesByValue {
    type Output = &'static str;

    fn poll(mut self: std::pin::Pin<&mut Self>, context: &mut Context<'_>) -> Poll<&'static str> {
        if self.0 {
            return Poll::Ready("woken");
        }
        self.0 = true;
        // The clone is woken by value, which is the way of waking under test.
        let waker = context.waker().clone();
        waker.wake();
        Poll::Pending
    }
}

#[test]
fn a_future_that_answers_at_once_is_answered() {
    assert_eq!(run(ready(7)), Ok(7));
    assert_eq!(run(async { "kit" }), Ok("kit"));
}

#[test]
fn a_future_that_asks_to_be_polled_again_is_polled_until_it_answers() {
    let yielding = Yielding {
        times: 3,
        polled: 0,
    };
    assert_eq!(run(yielding), Ok(4));
    assert_eq!(run(WakesByValue(false)), Ok("woken"));
}

#[test]
fn a_future_that_waits_unwoken_is_stalled_and_not_polled_for_ever() {
    assert_eq!(run(pending::<()>()), Err(Stalled));
    // Woken once, then waiting with nothing to wake it.
    let once = async {
        Yielding {
            times: 1,
            polled: 0,
        }
        .await;
        pending::<()>().await;
    };
    assert_eq!(run(once), Err(Stalled));
}

#[test]
fn a_stall_says_why_in_words_of_its_own() {
    assert_eq!(
        Stalled.to_string(),
        "it waited for something that nothing in the component wakes"
    );
}
