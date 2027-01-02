//! The host's clock: a function of Python's that answers the whole
//! milliseconds since the Unix epoch, read before an engine is called and
//! handed to it as the time it is told ([`Told`]), as the C ABI's host hands
//! it.
//!
//! An engine reads the time under a lock of its own. Read here first, the
//! clock runs while nothing of the engine is locked, so one that calls back
//! into the object that reads it is answered, and waits for nothing: read
//! by the engine under its lock, it would wait for that lock for good. The
//! engine never calls into Python.

use lunarlight_bridge::Instant;
use lunarlight_bridge::redact::Told;
use pyo3::prelude::*;

/// A clock of Python's and the time it told last, which the engine reads.
pub(crate) struct Clock {
    now: Py<PyAny>,
    told: Told,
}

impl Clock {
    /// The clock `now` reads, which has told no time yet.
    pub(crate) fn new(now: Py<PyAny>) -> Self {
        Self {
            now,
            told: Told::new(),
        }
    }

    /// What the engine reads the time from: what [`Clock::read`] told it
    /// last.
    pub(crate) const fn told(&self) -> &Told {
        &self.told
    }

    /// Reads the clock and tells the engine the time, before it is called.
    ///
    /// A clock that raises, or answers no whole number, tells no time, at
    /// which no value is let go and a recording is dated at no time. So does
    /// one that answers a time the engine does not hold, whose refusal is
    /// passed over as what a clock raises is. This is the one place a clock
    /// that fails is passed over: no package swallows what its clock raises
    /// again.
    pub(crate) fn read(&self, py: Python<'_>) {
        let read = self.now.bind(py).call0().ok();
        let milliseconds = read.and_then(|read| read.extract::<i64>().ok());
        self.told
            .set(milliseconds.and_then(|told| Instant::of(told).ok()));
    }
}
