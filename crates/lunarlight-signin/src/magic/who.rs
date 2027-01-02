//! Who may sign in by a link, as the application says.
//!
//! Whether an address is one of the application's, and whose it is, is
//! the application's to say: a table of accounts, a list of the invited,
//! or a domain it takes anyone of. This crate asks through the port here
//! and is told the subject a session is begun for, or that nobody signs
//! in by the address.

use crate::account::AccountsError;

lunarlight_port::port! {
    /// Who may sign in by an address: the port
    /// [`MagicLinks`](crate::MagicLinks) asks through, which the
    /// application implements over wherever it keeps them.
    ///
    /// An address is handed over trimmed and in lower case, as
    /// [`Passwords`](crate::Passwords) names every address. The subject
    /// answered is the application's own id of whoever signs in, of 1 to
    /// 128 bytes, and no secret: it travels in the link's token, which
    /// anyone who holds it reads it from.
    ///
    /// It is asked again as a link is opened, by the address the link was sent
    /// to: one that names another subject by then, or none, opens nothing. So
    /// one address answers one subject for as long as it is that person's.
    ///
    /// No answer of [`MagicLinks`](crate::MagicLinks) says which of the two
    /// this answered, so an implementation that takes as long to find
    /// nobody as to find somebody tells no more by its time.
    ///
    /// The method returns `impl Future + Send` and is no `async fn`, so that
    /// a host may move the work to another thread.
    pub trait Addresses: Sync {
        /// The subject of whoever signs in by `address`, or none where
        /// nobody may.
        ///
        /// # Errors
        ///
        /// [`AccountsError`] where what the application keeps them in did not
        /// answer.
        fn subject(&self, address: &str) -> impl Future<Output = Result<Option<String>, AccountsError>> + Send => subject_boxed;
    }

    /// [`Addresses`] as a trait object: every `Addresses` is one.
    ///
    /// `Addresses` returns a future of a type each implementation names,
    /// so it cannot be a `dyn Addresses`. This is the same port with the
    /// future boxed, for an application that chooses where its accounts
    /// are kept as it starts. A `dyn DynAddresses` is an [`Addresses`]
    /// again, and so are a reference to one, a `Box` of one and an `Arc`
    /// of one.
    pub trait DynAddresses;
}
