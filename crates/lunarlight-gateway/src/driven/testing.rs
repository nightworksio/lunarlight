//! Fake time a driven session's tests run on.

use std::future::Future;
use std::time::Duration;

use lunarlight_clock::{Clock as _, Timer as _};
use lunarlight_port::{Raced, first};
use lunarlight_testkit::{FakeClock, FakeTimer};

/// A clock at the epoch and a timer whose waits move it.
pub(crate) struct Held {
    pub(crate) clock: FakeClock,
    pub(crate) timer: FakeTimer,
}

impl Held {
    pub(crate) fn new() -> Self {
        let clock = FakeClock::default();
        let timer = FakeTimer::new(&clock);
        Self { clock, timer }
    }

    /// What `work` answers, where it does within `at` of now.
    pub(crate) fn within<F: Future>(&self, work: F, at: Duration) -> Option<F::Output> {
        match self.timer.ran(first(work, self.timer.sleep(at))).unwrap() {
            Raced::One(answer) => Some(answer),
            Raced::Other(()) => None,
        }
    }

    /// What `work` answers, within a day of fake time: a session that
    /// connects again for ever would otherwise hold the test.
    pub(crate) fn ran<F: Future>(&self, work: F) -> F::Output {
        self.within(work, Duration::from_hours(24))
            .expect("the work ends within a day")
    }

    /// The whole seconds since the epoch.
    pub(crate) fn seconds(&self) -> i64 {
        self.clock.now().as_second()
    }
}
