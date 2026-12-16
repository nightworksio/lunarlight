//! One thing a doctor checks.
//!
//! A check is a port in the sense every other one is: it is where a doctor
//! reaches whatever the project wants looked at, and most of what is worth
//! looking at is waited for (a secret read, a service asked). So it has the
//! shape every port has (ADR-0002): a plain trait whose method returns a
//! future that is `Send`, and a twin with the future boxed for the caller
//! that holds a list of them.

use crate::finding::Finding;

lunarlight_port::port! {
    /// One thing a doctor checks, and how to check it.
    ///
    /// No check ships with this crate. What is worth checking is a project's
    /// own business: its config, its store, its credentials. This is only the
    /// shape they share, so that one report can hold all of them.
    ///
    /// `run` returns `impl Future + Send` and is not an `async fn`, because an
    /// `async fn` in a trait cannot promise `Send`, and a host that spawns its
    /// work across threads could then run no check at all. An implementation
    /// is usually written as an `async` block all the same.
    ///
    /// `run` answers a [`Finding`] and never an error. A check that could not
    /// look, because the service was down or the file unreadable, has found
    /// something, and says so as a finding that fails or was skipped. A doctor
    /// that stops at the first check it cannot run tells its reader the least
    /// exactly when they need the most.
    ///
    /// The trait asks for `Sync` and not for `Send`, as every port does: a
    /// report runs its checks by reference. A reference to a check, a `Box`
    /// of one and an `Arc` of one are each a check.
    pub trait Check: Sync {
        /// What names the check in every report, and stays the same between
        /// runs and releases: `cache.reachable`, `backup.fresh`. A reader that
        /// is a program tells findings apart by it, so it is not a sentence and
        /// is not translated.
        fn id(&self) -> &str => id_erased;

        /// What is checked, in a few words a person reads: `The cache`.
        fn title(&self) -> &str => title_erased;

        /// Looks, and says what was found.
        fn run(&self) -> impl Future<Output = Finding> + Send => run_boxed;
    }

    /// [`Check`] as a trait object: every `Check` is one.
    ///
    /// `Check` returns a future of a type each implementation names, so it
    /// cannot be a `dyn Check`, and a doctor is a list of checks of different
    /// types. This is the same trait with the future boxed, so that the list is
    /// a `Vec<Box<dyn DynCheck>>`. The box is paid for only here: code generic
    /// over one `Check` never allocates to run it.
    ///
    /// A `dyn DynCheck` is a [`Check`] again, and so are a reference to one, a
    /// `Box` of one and an `Arc` of one, so [`Report::run`](crate::Report::run)
    /// takes a list of trait objects with no wrapper type between them.
    ///
    /// Its methods carry other names than `Check`'s, because every `Check` is
    /// both, and a call to `id` on one would otherwise name two methods.
    pub trait DynCheck;
}

#[cfg(any(test, feature = "testing"))]
pub mod testing {
    //! Checks for a test: one that answers the finding it is made with,
    //! and one that never answers. The crate's own tests take them, and so
    //! does a crate that tests what it builds of checks, such as an
    //! application's health routes, with the `testing` feature.

    use std::future::{Future, pending, ready};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::Check;
    use crate::finding::Finding;

    /// A check that answers the finding it was made with, and counts how
    /// often it was asked.
    pub struct Fixed {
        id: &'static str,
        title: &'static str,
        finding: Finding,
        asked: Arc<AtomicUsize>,
    }

    impl Fixed {
        /// The check `id`, titled `title`, which finds `finding`.
        #[must_use]
        pub fn new(id: &'static str, title: &'static str, finding: Finding) -> Self {
            Self {
                id,
                title,
                finding,
                asked: Arc::default(),
            }
        }

        /// How often it was asked.
        #[must_use]
        pub fn asked(&self) -> usize {
            self.asked.load(Ordering::SeqCst)
        }

        /// What counts how often it was asked, for a test that hands the
        /// check over and reads the count after.
        #[must_use]
        pub fn counter(&self) -> Arc<AtomicUsize> {
            Arc::clone(&self.asked)
        }
    }

    impl Check for Fixed {
        fn id(&self) -> &str {
            self.id
        }

        fn title(&self) -> &str {
            self.title
        }

        fn run(&self) -> impl Future<Output = Finding> + Send {
            self.asked.fetch_add(1, Ordering::SeqCst);
            ready(self.finding.clone())
        }
    }

    /// A check that never answers.
    pub struct Never;

    impl Check for Never {
        fn id(&self) -> &'static str {
            "never"
        }

        fn title(&self) -> &'static str {
            "What never answers"
        }

        fn run(&self) -> impl Future<Output = Finding> + Send {
            pending()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::task::Poll;

    use lunarlight_testkit::{poll_once, sendable};

    use super::testing::{Fixed, Never};
    use super::*;

    /// A doctor as one is written: generic over the port.
    async fn asked(check: &(impl Check + ?Sized)) -> (String, String, Finding) {
        let finding = check.run().await;
        (check.id().to_owned(), check.title().to_owned(), finding)
    }

    fn cache() -> Fixed {
        Fixed::new("cache", "The cache", Finding::ok("The cache answers."))
    }

    fn answered() -> Poll<(String, String, Finding)> {
        Poll::Ready((
            "cache".to_owned(),
            "The cache".to_owned(),
            Finding::ok("The cache answers."),
        ))
    }

    #[test]
    fn a_check_names_itself_and_says_what_it_found() {
        let check = cache();
        assert_eq!(poll_once(asked(&check)), answered());
        assert_eq!(check.asked(), 1);
    }

    #[test]
    fn a_check_handed_over_is_counted_by_its_counter() {
        let check = cache();
        let counter = check.counter();
        let boxed: Box<dyn DynCheck + Send> = Box::new(check);
        assert_eq!(poll_once(asked(&boxed)), answered());
        assert_eq!(poll_once(asked(&boxed)), answered());
        assert_eq!(counter.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[test]
    fn a_check_has_not_answered_until_it_says_so() {
        assert_eq!(poll_once(asked(&Never)), Poll::Pending);
        let erased: &dyn DynCheck = &Never;
        assert_eq!(poll_once(asked(&erased)), Poll::Pending);
        assert_eq!(
            (erased.id(), erased.title()),
            ("never", "What never answers")
        );
    }

    #[test]
    fn an_erased_check_answers_as_the_check_it_erases() {
        let check = cache();
        let erased: &dyn DynCheck = &check;
        assert_eq!(
            (erased.id_erased(), erased.title_erased()),
            ("cache", "The cache")
        );
        assert_eq!(
            poll_once(erased.run_boxed()),
            Poll::Ready(Finding::ok("The cache answers."))
        );
        assert_eq!(poll_once(asked(erased)), answered());
        assert_eq!(poll_once(asked(&erased)), answered());
        assert_eq!(check.asked(), 3);
    }

    #[test]
    fn an_owned_check_answers_as_the_check_it_owns() {
        let check = Arc::new(cache());
        let boxed: Box<dyn DynCheck + '_> = Box::new(&*check);
        assert_eq!(poll_once(asked(&boxed)), answered());
        let sendable: Box<dyn DynCheck + Send + '_> = Box::new(&*check);
        assert_eq!(poll_once(asked(&sendable)), answered());
        let shared: Arc<dyn DynCheck + Send> = Arc::clone(&check) as _;
        assert_eq!(poll_once(asked(&shared)), answered());
        assert_eq!(poll_once(asked(&check)), answered());
        assert_eq!(check.asked(), 4);
    }

    #[test]
    fn a_check_runs_in_a_future_another_thread_may_take() {
        // What `+ Send` on the port's future buys: a host that spawns its
        // work across threads can run a check inside it, through a trait
        // object too.
        let check = cache();
        assert_eq!(poll_once(sendable(asked(&check))), answered());
        let shared: Arc<dyn DynCheck + Send> = Arc::new(cache());
        let owned = sendable(async move { shared.run().await });
        assert_eq!(
            poll_once(owned),
            Poll::Ready(Finding::ok("The cache answers."))
        );
    }
}
