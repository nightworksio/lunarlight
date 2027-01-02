//! The work a session draws in, ended as it draws, for the tests of what the
//! session is after.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_rand::{Random, RandomError};

/// A source of random bytes that never answers the next draw once it is cut,
/// and has nothing to give any other.
#[derive(Default)]
pub(crate) struct Cut(AtomicBool);

impl Cut {
    /// The next draw never answers.
    pub(crate) fn next(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Random for Cut {
    fn fill(&self, _: &mut [u8]) -> Result<(), RandomError> {
        if self.0.swap(false, Ordering::Relaxed) {
            resume_unwind(Box::new("the work was ended"));
        }
        Err(RandomError::unavailable("nothing is given"))
    }
}

/// Whether `work` was ended before it answered.
pub(crate) fn ended<T>(work: impl FnOnce() -> T) -> bool {
    catch_unwind(AssertUnwindSafe(work)).is_err()
}
