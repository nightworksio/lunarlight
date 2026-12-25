//! Where a session stands, for a caller that keeps the time itself.
//!
//! A session names its next [`deadline`](Session::deadline) and waits
//! before it connects again as its [`Backoff`](crate::Backoff) says. A
//! caller that has a loop of its own, one beat timer and one wait before
//! every reconnection for each platform it holds, asks the session how
//! often it beats and whether Discord took it up, and keeps the wait
//! itself.

use std::time::Duration;

use lunarlight_rand::{Random, draw};

use super::{Session, Settings, State};

impl Settings {
    /// The same, leaving the wait before it connects again to the caller:
    /// a connection lost is told with a wait of nothing, no wait grows
    /// from one loss to the next, and no draw is taken for one. The
    /// session connects at the first [`tick`](Session::tick) after the
    /// loss, which the caller calls once its own wait is over.
    ///
    /// The wait Discord itself asks for is kept: a session Discord says
    /// cannot be taken up again identifies afresh no sooner than a second
    /// after it, and that wait is the one the loss is told with.
    #[must_use]
    pub fn caller_waits(self) -> Self {
        Self {
            caller_waits: true,
            ..self
        }
    }
}

impl<R: Random> Session<R> {
    /// How often the connection beats, as Discord's greeting said: nothing
    /// before a connection is greeted, and once it is lost.
    #[must_use]
    pub const fn beat_every(&self) -> Option<Duration> {
        match &self.state {
            State::Open(beat) => Some(beat.every),
            _ => None,
        }
    }

    /// Whether Discord took the session up on the connection it holds: it
    /// dispatched `READY` or `RESUMED` there. Not before, and not once the
    /// connection is lost.
    #[must_use]
    pub const fn taken_up(&self) -> bool {
        matches!(&self.state, State::Open(beat) if beat.ready)
    }

    /// How long the session waits before it connects again, at least
    /// `floor`: as its backoff says, one loss more counted, or `floor`
    /// alone where the wait is the caller's.
    pub(super) fn waited(&mut self, floor: Duration) -> Duration {
        if self.settings.caller_waits {
            return floor;
        }
        let wait = self
            .settings
            .backoff
            .wait(self.failures, draw(&self.random))
            .max(floor);
        self.failures = self.failures.saturating_add(1);
        wait
    }
}
