//! Futures that a test polls by hand, with no runtime.
//!
//! Every fake answers at once, and a component made of them does too. A test of
//! one polls its future a single time with a waker that does nothing: what has
//! not answered by then waits for something no fake will ever wake, and that is
//! the failure. So no runtime is brought in, and a core crate's tests build
//! wherever the crate does.

use std::fmt;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// Polls `future` once, with a waker that does nothing, and drops it. For the
/// test that asks whether a future waits, as well as what it answers.
pub fn poll_once<F: Future>(future: F) -> Poll<F::Output> {
    pin!(future).poll(&mut Context::from_waker(Waker::noop()))
}

/// What `future` answers when it is polled once: for a future made of fakes,
/// which answer at once.
///
/// # Errors
///
/// When it has not answered, and so waits for something.
pub fn answered<F: Future>(future: F) -> Result<F::Output, StillWaiting> {
    match poll_once(future) {
        Poll::Ready(answer) => Ok(answer),
        Poll::Pending => Err(StillWaiting),
    }
}

/// A future that did not answer when it was polled once.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct StillWaiting;

impl StillWaiting {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "still_waiting"
    }
}

impl fmt::Display for StillWaiting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "the future did not answer when it was polled once: it waits for something \
             that nothing in the test will wake",
        )
    }
}

/// The sentence, so that a test that unwraps the error shows it as it reads.
impl fmt::Debug for StillWaiting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for StillWaiting {}

#[cfg(test)]
mod tests {
    use std::future::{pending, ready};

    use super::*;
    use crate::testing::a_turn;

    #[test]
    fn a_future_that_answers_at_once_is_answered() {
        assert_eq!(answered(ready(7)), Ok(7));
        assert_eq!(answered(async { "made of fakes" }), Ok("made of fakes"));
        assert_eq!(poll_once(ready(7)), Poll::Ready(7));
    }

    #[test]
    fn a_future_that_waits_is_said_to() {
        assert_eq!(poll_once(pending::<u8>()), Poll::Pending);
        assert_eq!(poll_once(a_turn()), Poll::Pending, "one poll, and no more");
        let waiting = answered(pending::<u8>()).unwrap_err();
        assert_eq!(waiting.kind(), "still_waiting");
        assert_eq!(
            waiting.to_string(),
            "the future did not answer when it was polled once: it waits for something \
             that nothing in the test will wake"
        );
        assert_eq!(format!("{waiting:?}"), waiting.to_string());
    }
}
