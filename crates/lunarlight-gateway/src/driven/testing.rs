//! Fake time a driven session's tests run on.

use std::future::Future;
use std::sync::Mutex;
use std::time::Duration;

use lunarlight_clock::{Clock as _, Timer as _};
use lunarlight_port::{Raced, first};
use lunarlight_testkit::{StoppedClock, StoppedTimer};

use crate::{Error, Flow};

/// A clock at the epoch and a timer whose waits move it.
pub(crate) struct Held {
    pub(crate) clock: StoppedClock,
    pub(crate) timer: StoppedTimer,
}

impl Held {
    pub(crate) fn new() -> Self {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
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

/// A bot or an app that writes down what it is handed, and stops on the
/// first thing it writes down as `stop`: each platform's tests write its
/// handler over it.
pub(crate) struct Noted {
    stop: &'static str,
    seen: Mutex<Vec<String>>,
}

impl Noted {
    pub(crate) fn stopping_on(stop: &'static str) -> Self {
        let seen = Mutex::new(Vec::new());
        Self { stop, seen }
    }

    /// Writes `what` down, and stops where it is `stop`.
    pub(crate) fn note(&self, what: String) -> Flow {
        let stop = what == self.stop;
        self.seen.lock().unwrap().push(what);
        if stop { Flow::Stop } else { Flow::On }
    }

    /// Writes down a frame that was not read, by why.
    pub(crate) fn unread(&self, error: &Error) -> Flow {
        self.note(format!("unreadable {:?}", error.reason()))
    }

    pub(crate) fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}
