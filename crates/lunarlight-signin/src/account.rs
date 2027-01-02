//! The application's accounts, as a password's work reads and writes
//! them, and how an address is named.
//!
//! Where an account is kept, and what else it holds, is the
//! application's: a table it wrote, or a directory it asks. This crate
//! reads an account by its address or its subject, and writes a password's
//! hash and that an address is verified, through the port here.

use std::fmt;

use lunarlight_locale::Tag;
use lunarlight_secret::Secret;

use crate::contacts::Contact;
use crate::refused::SignInError;

/// The most bytes of an address: the longest path a mail is sent to (RFC
/// 5321, section 4.5.3.1.3, less its brackets).
pub const MOST_ADDRESS: usize = 254;

/// An account, as much of it as a password's work reads: whose it is, the
/// address it signs in by, its password's hash where it has a password,
/// whether its address is verified, and the language its person reads.
///
/// Its `Debug` shows its subject and its address, which are the
/// application's own and no secret, and its hash redacted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub(crate) subject: String,
    pub(crate) address: String,
    pub(crate) hash: Option<Secret<String>>,
    pub(crate) verified: bool,
    pub(crate) language: Option<Tag>,
}

impl Account {
    /// The account of `subject`, the application's own id of it, which
    /// signs in by `address`: with no password, and its address not
    /// verified.
    #[must_use]
    pub fn new(subject: impl Into<String>, address: impl Into<String>) -> Self {
        Self {
            subject: subject.into(),
            address: address.into(),
            hash: None,
            verified: false,
            language: None,
        }
    }

    /// It, with the password whose hash is `hash`, as
    /// [`Accounts::add`] and [`Accounts::keep`] were handed it.
    #[must_use]
    pub fn password(mut self, hash: Secret<String>) -> Self {
        self.hash = Some(hash);
        self
    }

    /// It, its address verified or not.
    #[must_use]
    pub const fn verified(mut self, verified: bool) -> Self {
        self.verified = verified;
        self
    }

    /// It, its person reading `language`, as they chose on a page of the
    /// application's: what a notice is worded in, whatever request led to it.
    ///
    /// An address says nothing of a language, so an application that knows
    /// none leaves it out.
    #[must_use]
    pub fn reads(mut self, language: Tag) -> Self {
        self.language = Some(language);
        self
    }

    /// Whose it is: the application's id, which a session begun for it
    /// carries.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// The address it signs in by, and that its mail is sent to.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The language its person reads, where the application keeps one.
    #[must_use]
    pub const fn language(&self) -> Option<&Tag> {
        self.language.as_ref()
    }

    /// Whether its address is verified.
    #[must_use]
    pub const fn is_verified(&self) -> bool {
        self.verified
    }

    /// Its password's hash, as [`Accounts::add`] and [`Accounts::keep`] were
    /// handed it: for an [`Accounts`] to compare with the one it is told a new
    /// one is kept in place of.
    #[must_use]
    pub const fn hash(&self) -> Option<&Secret<String>> {
        self.hash.as_ref()
    }

    /// Whether it has a password: an account that signs in at a provider
    /// or by a passkey alone has none.
    #[must_use]
    pub const fn has_password(&self) -> bool {
        self.hash.is_some()
    }

    /// Where its person is sent a notice, and in which language.
    pub(crate) fn contact(self) -> Contact {
        Contact {
            address: self.address,
            language: self.language,
        }
    }
}

/// A password's hash to be kept, and the one it is kept in place of: what
/// [`Accounts::keep`] is handed.
#[derive(Debug, Clone, Copy)]
pub struct NewHash<'h> {
    was: Option<&'h Secret<String>>,
    hash: &'h Secret<String>,
}

impl<'h> NewHash<'h> {
    /// `hash`, in place of the one the account `was` read with.
    #[must_use]
    pub const fn over(was: &'h Account, hash: &'h Secret<String>) -> Self {
        Self {
            was: was.hash.as_ref(),
            hash,
        }
    }

    /// The hash the account has still, or none where it has no password: with
    /// another, it is left as it is.
    #[must_use]
    pub const fn was(self) -> Option<&'h Secret<String>> {
        self.was
    }

    /// The hash the account has from here on.
    #[must_use]
    pub const fn hash(self) -> &'h Secret<String> {
        self.hash
    }
}

/// The accounts did not answer: what an [`Accounts`] says of any failure
/// of its own, whose reason is its own to log.
///
/// It holds nothing, as what failed may quote an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AccountsError;

impl fmt::Display for AccountsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the accounts did not answer")
    }
}

impl std::error::Error for AccountsError {}

impl AccountsError {
    /// Its kind, in `snake_case`: `unkept`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unkept"
    }
}

lunarlight_port::port! {
    /// The application's accounts: the port [`Passwords`](crate::Passwords)
    /// reads and writes them through, which the application implements over
    /// wherever it keeps them.
    ///
    /// An address is handed over trimmed and in lower case, as
    /// [`Passwords`](crate::Passwords) names every address, so the
    /// application keeps and compares addresses as it is handed them. A
    /// password's hash is text of at most 256 bytes, kept as it is handed
    /// over and handed back as it was kept.
    ///
    /// A [`keep`](Self::keep) that looks and then writes, or that leaves out
    /// what it is told the hash was, signs everybody in all the same and lets
    /// an old password undo a reset. `accounts_conformance` of
    /// `lunarlight-testkit` is the suite an application holds its own to.
    ///
    /// Each method returns `impl Future + Send` and is no `async fn`, so that
    /// a host may move the work to another thread.
    pub trait Accounts: Sync {
        /// The account that signs in by `address`, or none.
        ///
        /// # Errors
        ///
        /// [`AccountsError`] where the accounts did not answer.
        fn find(&self, address: &str) -> impl Future<Output = Result<Option<Account>, AccountsError>> + Send => find_boxed;

        /// The account of `subject`, or none.
        ///
        /// # Errors
        ///
        /// [`AccountsError`] where the accounts did not answer.
        fn of(&self, subject: &str) -> impl Future<Output = Result<Option<Account>, AccountsError>> + Send => of_boxed;

        /// A new account that signs in by `address` with the password whose
        /// hash is `hash`, its address not verified: its subject, or none
        /// where an account signs in by the address already.
        ///
        /// The check and the write are one step, such as an insert a unique
        /// key refuses: of two requests for one address at once, one makes
        /// the account.
        ///
        /// # Errors
        ///
        /// [`AccountsError`] where the accounts did not answer.
        fn add(&self, address: &str, hash: &Secret<String>) -> impl Future<Output = Result<Option<String>, AccountsError>> + Send => add_boxed;

        /// The password of the account of `subject`, kept as `new`'s
        /// [`hash`](NewHash::hash) in place of the one it
        /// [`was`](NewHash::was): whether it was, which it is not where the
        /// account has another by then, or is gone.
        ///
        /// The check and the write are one step, such as an `UPDATE` whose
        /// `WHERE` names the old hash: a password judged against the old one
        /// is then never written over the one a reset kept meanwhile.
        ///
        /// # Errors
        ///
        /// [`AccountsError`] where the accounts did not answer.
        fn keep(&self, subject: &str, new: NewHash<'_>) -> impl Future<Output = Result<bool, AccountsError>> + Send => keep_boxed;

        /// The address of the account of `subject`, kept as verified.
        ///
        /// # Errors
        ///
        /// [`AccountsError`] where the accounts did not answer.
        fn verify(&self, subject: &str) -> impl Future<Output = Result<(), AccountsError>> + Send => verify_boxed;
    }

    /// [`Accounts`] as a trait object: every `Accounts` is one.
    ///
    /// `Accounts` returns futures of types each implementation names, so
    /// it cannot be a `dyn Accounts`. This is the same port with the
    /// futures boxed, for an application that chooses where its accounts
    /// are kept as it starts. A `dyn DynAccounts` is an [`Accounts`]
    /// again, and so are a reference to one, a `Box` of one and an `Arc`
    /// of one.
    pub trait DynAccounts;
}

/// `address` as every address is named here: trimmed, and in lower case,
/// so that one mailbox written two ways is one address to an account and
/// to a limit. None where it is empty or longer than [`MOST_ADDRESS`].
pub(crate) fn named(address: &str) -> Option<String> {
    let name = address.trim().to_lowercase();
    (!name.is_empty() && name.len() <= MOST_ADDRESS).then_some(name)
}

/// Accounts that did not answer, as a refusal.
pub(crate) const fn unkept(_: AccountsError) -> SignInError {
    SignInError::Accounts
}
