//! What the tests of the question loop share: the task a step asks, and
//! the answer a step is done with.

#![cfg(any(feature = "messageformat", feature = "webhook"))]

use crate::{Failure, Step, Task};

/// The task `step` asks, where it asks one.
pub(crate) fn asked<T>(step: Step<T>) -> Task<T> {
    match step {
        Step::Asks(task) => task,
        Step::Done(_) => panic!("it asked nothing"),
    }
}

/// What `step` is done with, where it asks nothing.
pub(crate) fn done<T>(step: Step<T>) -> Result<T, Failure> {
    match step {
        Step::Done(done) => done,
        Step::Asks(task) => panic!("it asked {}", task.question()),
    }
}
