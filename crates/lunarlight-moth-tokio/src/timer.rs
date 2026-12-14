//! Waiting, on tokio's timer.

use std::future::Future;
use std::time::Duration;

use lunarlight_clock::Timer;

/// A wait on tokio's timer: the `Timer` a native process hands the parts
/// of an application that wait, a migration's runner among them.
///
/// It runs on the process's monotonic clock, which no correction of the
/// wall clock moves, so a wait is as long as it was asked to be.
#[derive(Debug, Clone, Copy, Default)]
pub struct TokioTimer;

impl Timer for TokioTimer {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        tokio::time::sleep(duration)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_clock::Clock as _;

    use super::*;

    #[tokio::test]
    async fn a_wait_lasts_as_long_as_it_was_asked_to() {
        let clock = lunarlight_clock::SystemClock;
        let before = clock.now();
        TokioTimer.sleep(Duration::from_millis(20)).await;
        let waited = clock
            .now()
            .as_millisecond()
            .saturating_sub(before.as_millisecond());
        assert!(waited >= 20, "waited {waited} ms");
    }
}
