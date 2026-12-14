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

/// Why a future did not answer: it waits for something that nothing in a
/// Spin component will ever wake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Stalled;

impl fmt::Display for Stalled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("it waited for something that nothing in the component wakes")
    }
}

impl std::error::Error for Stalled {}

/// What `future` answers, polled until it does.
///
/// A Spin component has no executor, and the kit's Spin adapters wait in
/// the host, so their futures answer when they are first polled. A future
/// that wakes itself, as one that yields does, is polled again; one that
/// waits without having been woken waits for something no call of this
/// component will make, and is [`Stalled`] rather than polled for ever.
pub(crate) fn run<F: Future>(future: F) -> Result<F::Output, Stalled> {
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
