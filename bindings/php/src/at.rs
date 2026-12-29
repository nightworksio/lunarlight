//! The clock a crate reads, for a call that asked PHP's clock once.

use jiff::Timestamp;

/// The clock a crate reads: the moment the caller's clock, or PHP's, told
/// just before the call. A PHP value is not `Sync`, so a crate cannot hold
/// the caller's clock, and it is asked once, before the crate is called.
#[derive(Debug, Clone, Copy)]
pub(crate) struct At(pub(crate) Timestamp);

impl lunarlight_clock::Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}
