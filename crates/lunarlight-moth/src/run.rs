//! Running a future to its answer where nothing else runs it.

use std::fmt;
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};

/// Whether a future asked to be polled again.
#[derive(Default)]
struct Woken(AtomicBool);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Why a future did not answer: it waits for something that nothing on its
/// host will ever wake, as [`run`] says.
///
/// It is what became of the future, as `Poll::Pending` is, and no error of its
/// own: a host that answers a request answers it as
/// [`Unserved::Waited`](crate::Unserved::Waited).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stalled;

impl fmt::Display for Stalled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("it waited for something that nothing here wakes")
    }
}

/// What `future` answers, polled until it does.
///
/// It is for a host that runs a program for one event and has no executor, as
/// Spin and Compute do. What a port of such a host is asked it waits for in the
/// host, so its future answers when it is first polled. A future that wakes
/// itself, as one that yields does, is polled again; one that waits without
/// having been woken waits for something no call of the program will make, and
/// is [`Stalled`] rather than polled for ever.
///
/// ```
/// use lunarlight_moth::{Stalled, run};
///
/// assert_eq!(run(async { 7 }), Ok(7));
/// assert_eq!(run(std::future::pending::<u8>()), Err(Stalled));
/// ```
///
/// # Errors
///
/// [`Stalled`] where the future waits and nothing woke it.
pub fn run<F: Future>(future: F) -> Result<F::Output, Stalled> {
    let woken = Arc::new(Woken::default());
    let waker = Waker::from(Arc::clone(&woken));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(answer) = future.as_mut().poll(&mut context) {
            return Ok(answer);
        }
        if !woken.0.swap(false, Ordering::SeqCst) {
            return Err(Stalled);
        }
    }
}

#[cfg(test)]
mod tests;
