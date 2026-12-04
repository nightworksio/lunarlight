//! What the tests of more than one module share.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// What `future` answers, for a future that answers at once, as every one
/// in this crate does: nothing here waits, so no runtime is brought in to
/// wait for it.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    let mut answer = None;
    let _: Poll<()> = pin!(future)
        .poll(&mut Context::from_waker(Waker::noop()))
        .map(|ready| answer = Some(ready));
    answer.expect("a future of this crate answers at once")
}
