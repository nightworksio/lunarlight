//! Waiting, on the runtime's timer.

use std::future::Future;
use std::time::Duration;

use lunarlight_clock::Timer;
use send_wrapper::SendWrapper;

/// A wait on the runtime's `setTimeout`: the `Timer` a Worker paces a
/// stream of events by, and hands the parts of an application that wait.
///
/// A Worker runs on one thread, so the wait, which is the runtime's, is
/// `Send` as the port asks. Its clock stands still while the isolate
/// computes, as the platform has it, so a wait ends no earlier than the
/// isolate last waited on its I/O and as long after.
#[derive(Debug, Clone, Copy, Default)]
pub struct WorkersTimer;

impl Timer for WorkersTimer {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        SendWrapper::new(worker::Delay::from(duration))
    }
}
