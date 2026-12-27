//! Where the steps of an instance are recorded: the port each engine of
//! workflows gives.

use std::fmt;
use std::time::Duration;

use lunarlight_port::Boxed;

use crate::stop::Stop;

/// The work of one try of a step, which has not begun: what a [`Journal`]
/// runs where the try has no record yet, and whose answer it records.
///
/// What it answers is the try's record as the crate writes it, its value
/// and what came of it: a journal keeps those bytes as they are, and hands
/// them back as they were.
pub struct Work(Box<dyn FnOnce() -> Boxed<'static, Vec<u8>> + Send>);

/// The work is the application's, and shows nothing.
impl fmt::Debug for Work {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Work").finish_non_exhaustive()
    }
}

impl Work {
    /// The work `begin` begins, once it is asked for.
    pub(crate) fn new(begin: impl FnOnce() -> Boxed<'static, Vec<u8>> + Send + 'static) -> Self {
        Self(Box::new(begin))
    }

    /// The work, begun and done: the record of its try.
    pub async fn done(self) -> Vec<u8> {
        (self.0)().await
    }
}

lunarlight_port::port! {
    /// Where the steps of one run of an instance are recorded: what makes a
    /// step survive a restart.
    ///
    /// Each step is recorded under its key, once. A run that finds a record
    /// under a key reads it back and does not do the work again; one that
    /// finds none does the work and records what it answered before the
    /// next step is asked for. A run after a restart replays the instance
    /// from its start, each step it recorded read back, and goes on at the
    /// first step that has no record.
    ///
    /// A host with workflows of its own gives one over its own steps, and
    /// [`Engine`](crate::Engine) gives one over a store's `Kv`, held by a
    /// lease. The keys are the crate's own, each a step's name, the number
    /// of its turn among the steps of that name and the number of its try,
    /// so that no two steps of a run share one.
    pub trait Journal: Sync {
        /// The start of the instance whose steps it records: a name each
        /// start of an instance has of its own, kept by the host, which
        /// each try's [`Attempt::key`](crate::Attempt::key) carries, so
        /// that an instance forgotten and started again under its id
        /// keys its work afresh. It is the same on every run of one start.
        fn start(&self) -> &str => start_erased;

        /// The record kept under `step`, or else `work`'s, recorded first.
        ///
        /// # Errors
        ///
        /// [`Stop`] where the run cannot go on: the runner lost the
        /// instance, or the record could not be read or written.
        fn record(&self, step: &str, work: Work) -> impl Future<Output = Result<Vec<u8>, Stop>> + Send => record_boxed;

        /// Answers once `wait` has passed since the run that first asked
        /// for the sleep `step` asked for it.
        ///
        /// # Errors
        ///
        /// [`Stop::asleep`] where the wait is not over and the runner does
        /// not wait for it itself, so that the instance goes on later; and
        /// as [`record`](Self::record).
        fn sleep(&self, step: &str, wait: Duration) -> impl Future<Output = Result<(), Stop>> + Send => sleep_boxed;

        /// Tells whoever runs the application `said`, about the instance,
        /// once for the step `step`: that it waits for a version that reads
        /// what this one cannot. It names the instance, its workflow and a
        /// step, and never a value.
        ///
        /// It is told before each such wait, and a run after a restart tells it
        /// again of the waits that are over, so a host that writes it at once
        /// records that it did. One that says nothing of its own keeps this,
        /// which tells nobody.
        ///
        /// # Errors
        ///
        /// As [`record`](Self::record).
        fn note(&self, step: &str, said: &str) -> impl Future<Output = Result<(), Stop>> + Send => note_boxed {
            let _ = (step, said);
            std::future::ready(Ok(()))
        }
    }

    /// [`Journal`] as a trait object: every `Journal` is one.
    pub trait DynJournal;
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::answered;

    use super::*;

    #[test]
    fn work_begins_only_once_it_is_asked_for() {
        let work = Work::new(|| Box::pin(async { b"done".to_vec() }));
        assert_eq!(format!("{work:?}"), "Work { .. }");
        assert_eq!(answered(work.done()).unwrap(), b"done");
    }
}
