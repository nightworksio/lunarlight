//! One thing a doctor checks.
//!
//! A check is a port in the sense every other one is: it is where a doctor
//! reaches whatever the project wants looked at, and most of what is worth
//! looking at is waited for (a secret read, a service asked). So it has the
//! shape every port has (ADR-0002): a plain trait whose method returns a
//! future that is `Send`, and a twin with the future boxed for the caller
//! that holds a list of them.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::finding::Finding;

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
/// report runs its checks by reference.
pub trait Check: Sync {
    /// What names the check in every report, and stays the same between
    /// runs and releases: `cache.reachable`, `backup.fresh`. A reader that
    /// is a program tells findings apart by it, so it is not a sentence and
    /// is not translated.
    fn id(&self) -> &str;

    /// What is checked, in a few words a person reads: `The cache`.
    fn title(&self) -> &str;

    /// Looks, and says what was found.
    fn run(&self) -> impl Future<Output = Finding> + Send;
}

/// A future boxed, as a trait object's methods return one.
pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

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
pub trait DynCheck: Sync {
    /// What names the check, as [`Check::id`] answers.
    fn id_erased(&self) -> &str;

    /// What is checked, as [`Check::title`] answers.
    fn title_erased(&self) -> &str;

    /// Looks, and says what was found.
    fn run_boxed(&self) -> Boxed<'_, Finding>;
}

impl<C: Check> DynCheck for C {
    fn id_erased(&self) -> &str {
        self.id()
    }

    fn title_erased(&self) -> &str {
        self.title()
    }

    fn run_boxed(&self) -> Boxed<'_, Finding> {
        Box::pin(self.run())
    }
}

impl Check for dyn DynCheck + '_ {
    fn id(&self) -> &str {
        self.id_erased()
    }

    fn title(&self) -> &str {
        self.title_erased()
    }

    fn run(&self) -> impl Future<Output = Finding> + Send {
        self.run_boxed()
    }
}

/// The trait object a caller moves to another thread is another type to the
/// compiler, and it is a check as well.
impl Check for dyn DynCheck + Send + '_ {
    fn id(&self) -> &str {
        self.id_erased()
    }

    fn title(&self) -> &str {
        self.title_erased()
    }

    fn run(&self) -> impl Future<Output = Finding> + Send {
        self.run_boxed()
    }
}

/// A borrowed check is a check, so a report runs `&dyn DynCheck` as readily
/// as a check it owns.
impl<C: Check + ?Sized> Check for &C {
    fn id(&self) -> &str {
        (**self).id()
    }

    fn title(&self) -> &str {
        (**self).title()
    }

    fn run(&self) -> impl Future<Output = Finding> + Send {
        (**self).run()
    }
}

/// A boxed check is a check: this is how a doctor holds the ones it chose
/// at run time.
impl<C: Check + ?Sized> Check for Box<C> {
    fn id(&self) -> &str {
        (**self).id()
    }

    fn title(&self) -> &str {
        (**self).title()
    }

    fn run(&self) -> impl Future<Output = Finding> + Send {
        (**self).run()
    }
}

/// A shared check is a check. It asks for `Send` as well, because an `Arc`
/// is `Sync` only when what it shares may also be dropped on another thread.
impl<C: Check + Send + ?Sized> Check for Arc<C> {
    fn id(&self) -> &str {
        (**self).id()
    }

    fn title(&self) -> &str {
        (**self).title()
    }

    fn run(&self) -> impl Future<Output = Finding> + Send {
        (**self).run()
    }
}

#[cfg(test)]
pub(crate) mod testing {
    //! The checks and the one-poll executor the crate's tests share.

    use std::future::{Future, pending, ready};
    use std::pin::pin;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Context, Poll, Waker};

    use super::Check;
    use crate::finding::Finding;

    /// A check that answers the finding it was made with, and counts how
    /// often it was asked.
    pub(crate) struct Fixed {
        pub(crate) id: &'static str,
        pub(crate) title: &'static str,
        pub(crate) finding: Finding,
        pub(crate) asked: AtomicUsize,
    }

    impl Fixed {
        pub(crate) fn new(id: &'static str, title: &'static str, finding: Finding) -> Self {
            Self {
                id,
                title,
                finding,
                asked: AtomicUsize::new(0),
            }
        }

        pub(crate) fn asked(&self) -> usize {
            self.asked.load(Ordering::SeqCst)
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
    pub(crate) struct Never;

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

    /// Polls `future` once, with no executor: these checks answer at once
    /// or never.
    pub(crate) fn polled<F: Future>(future: F) -> Poll<F::Output> {
        let mut future = pin!(future);
        future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
    }

    /// What `future` answers when it is polled once: for futures made of
    /// checks that answer at once.
    pub(crate) fn answered<F: Future>(future: F) -> F::Output {
        let mut answer = None;
        if let Poll::Ready(found) = polled(future) {
            answer = Some(found);
        }
        answer.expect("every check of the future answers at once")
    }
}

#[cfg(test)]
mod tests {
    use std::task::Poll;

    use super::testing::{Fixed, Never, polled};
    use super::*;

    /// A doctor as one is written: generic over the port.
    async fn asked(check: &(impl Check + ?Sized)) -> (String, String, Finding) {
        let finding = check.run().await;
        (check.id().to_owned(), check.title().to_owned(), finding)
    }

    fn sendable<T: Send>(value: T) -> T {
        value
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
        assert_eq!(polled(asked(&check)), answered());
        assert_eq!(check.asked(), 1);
    }

    #[test]
    fn a_check_has_not_answered_until_it_says_so() {
        assert_eq!(polled(asked(&Never)), Poll::Pending);
        let erased: &dyn DynCheck = &Never;
        assert_eq!(polled(asked(&erased)), Poll::Pending);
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
            polled(erased.run_boxed()),
            Poll::Ready(Finding::ok("The cache answers."))
        );
        assert_eq!(polled(asked(erased)), answered());
        assert_eq!(polled(asked(&erased)), answered());
        assert_eq!(check.asked(), 3);
    }

    #[test]
    fn an_owned_check_answers_as_the_check_it_owns() {
        let check = Arc::new(cache());
        let boxed: Box<dyn DynCheck + '_> = Box::new(&*check);
        assert_eq!(polled(asked(&boxed)), answered());
        let sendable: Box<dyn DynCheck + Send + '_> = Box::new(&*check);
        assert_eq!(polled(asked(&sendable)), answered());
        let shared: Arc<dyn DynCheck + Send> = Arc::clone(&check) as _;
        assert_eq!(polled(asked(&shared)), answered());
        assert_eq!(polled(asked(&check)), answered());
        assert_eq!(check.asked(), 4);
    }

    #[test]
    fn a_check_runs_in_a_future_another_thread_may_take() {
        // What `+ Send` on the port's future buys: a host that spawns its
        // work across threads can run a check inside it, through a trait
        // object too.
        let check = cache();
        assert_eq!(polled(sendable(asked(&check))), answered());
        let shared: Arc<dyn DynCheck + Send> = Arc::new(cache());
        let owned = sendable(async move { shared.run().await });
        assert_eq!(
            polled(owned),
            Poll::Ready(Finding::ok("The cache answers."))
        );
    }
}
