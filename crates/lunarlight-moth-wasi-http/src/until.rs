//! The moment by which a body has to have gone by. This file compiles only
//! for a component, and is proved by the hosts' suite, asked of each host
//! built over this crate.

use std::time::Duration;

use wasip2::clocks::monotonic_clock::subscribe_duration;
use wasip2::io::poll::{Pollable, poll};

/// A moment of the host's clock.
///
/// A component has no timer, but its host waits for one of several things
/// at once, so a wait for a client ends at this moment however long the
/// client sends nothing.
pub(crate) struct Until(Pollable);

impl Until {
    /// The moment `within` from now.
    pub(crate) fn after(within: Duration) -> Self {
        let nanoseconds = u64::try_from(within.as_nanos()).unwrap_or(u64::MAX);
        Self(subscribe_duration(nanoseconds))
    }

    /// Whether `awaited` is ready before the moment, once either is. Past
    /// the moment it is not, ready or not, or a client that sends a byte at a
    /// time would never be late.
    pub(crate) fn waited_for(&self, awaited: &Pollable) -> bool {
        !poll(&[awaited, &self.0]).contains(&1)
    }
}
