//! The work an application does once it has answered, which no request
//! waits for: what a feature crate kept, sent on.

use lunarlight_port::{Boxed, all};

/// What a host does once the work it was handed is done, which says how
/// long that work may wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Then {
    /// It goes on, and asks again: a native process asks each second, so
    /// work that gathers more before it is sent may wait for more.
    Runs,
    /// It may be stopped or frozen once the work is done, as a serverless
    /// instance is between its events, or as a process is once it is told
    /// to stop: whatever is held is done now, or it may never be.
    Stops,
}

lunarlight_port::port! {
    /// Work an application does after it has answered a request or run a
    /// job, which no request waits for: a feature crate's spans sent to
    /// their collector, or its metrics written.
    ///
    /// The core names no feature crate, so an application hands each to
    /// [`App::after`](crate::App::after), and its host asks for the work
    /// through [`App::afterwards`](crate::App::afterwards) where it can do
    /// work that answers no one: after a Worker's answer, through
    /// `waitUntil`; after a Compute service or a Spin component has sent
    /// its answer; between two of Lambda's invocations; and each second,
    /// and once more as it stops, in a native process.
    ///
    /// A host says that it does with [`Runs::afterwards`](crate::Runs::afterwards),
    /// and an application that has such work does not start on one that does
    /// not.
    pub trait After: Sync {
        /// The work to do now, or `None` where there is none: `then` says
        /// what the host does once it is done, so whether what is held may
        /// wait.
        ///
        /// The work is asked for while the host keeps serving, so it holds
        /// what it needs and borrows nothing; and it may be cut, where the
        /// host is stopped before it is done.
        fn after(&self, then: Then) -> Option<Boxed<'static, ()>> => after_erased;
    }

    /// [`After`] as a trait object: every `After` is one, which is how an
    /// application keeps the work of the feature crates it is handed.
    pub trait DynAfter;
}

/// The work an application was handed, in the order it was handed it.
#[derive(Default)]
pub(crate) struct Afters(Vec<Box<dyn DynAfter + Send>>);

impl Afters {
    /// The same, doing `after` beside those before it.
    pub(crate) fn push(&mut self, after: Box<dyn DynAfter + Send>) {
        self.0.push(after);
    }

    /// Whether it was handed none.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// What each has to do now, or `None` where none has any. Each is done
    /// beside the others, so that a mail server that does not answer keeps
    /// no span from its collector.
    pub(crate) fn work(&self, then: Then) -> Option<Boxed<'static, ()>> {
        let works: Vec<Boxed<'static, ()>> = self
            .0
            .iter()
            .filter_map(|after| after.after(then))
            .collect();
        if works.is_empty() {
            return None;
        }
        Some(Box::pin(all(works)))
    }
}

#[cfg(test)]
mod tests;
