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
