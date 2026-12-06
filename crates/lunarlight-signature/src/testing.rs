//! What the tests of several modules need alike.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// What `future` answers, polled once: every future here answers at once.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("the future did not answer at once"),
    }
}

/// The bytes `text` writes in hexadecimal.
pub(crate) fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
        .collect()
}
