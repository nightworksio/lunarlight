//! The timer this crate's own tests wait by. `StoppedTimer` is the testkit's,
//! which is built on this crate and so on another build of its ports.

use std::future::{Future, ready};
use std::sync::Mutex;
use std::time::Duration;

use crate::Timer;

/// A timer that notes each wait it is asked for and waits for none.
#[derive(Default)]
pub(crate) struct Noted(Mutex<Vec<Duration>>);

impl Noted {
    /// Each wait it was asked for, in their order.
    pub(crate) fn asked(&self) -> Vec<Duration> {
        self.0.lock().unwrap().clone()
    }
}

impl Timer for Noted {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        self.0.lock().unwrap().push(duration);
        ready(())
    }
}
