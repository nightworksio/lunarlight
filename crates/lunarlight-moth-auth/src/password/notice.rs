//! What a password's work sends a person, and the port it is sent
//! through.
//!
//! A link that resets a password or verifies an address reaches its
//! person by mail, or by whatever else the application sends with. What
//! is sent, in which words and through which service, is the
//! application's: it is handed a [`Notice`], and writes the token into
//! the link itself.
//!
//! A link that signs a person in is handed over written: the mail the
//! application worded for it, the link in its text and escaped in its
//! HTML part.

use std::fmt;
use std::future::Future;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use lunarlight_token::Token;

use crate::magic::Letter;

/// What a person is sent, and at which address.
///
/// A token in it is a [`Token`], which never prints: it leaves through
/// `expose`, where the application writes it into the link. So the
/// `Debug` of a notice, which is written by hand over the token's own,
/// shows its address and its token redacted, and a mail that holds a link
/// as a [`Letter`] shows itself: by its subject alone.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Notice {
    /// The link that verifies the address: an account was just made for
    /// it, or its holder asked for the link again.
    Verify {
        /// The address the account signs in by.
        address: String,
        /// The token [`Passwords::verify`](crate::Passwords::verify)
        /// takes.
        token: Token,
        /// How long the token lasts from when it was made.
        lasts: Duration,
    },
    /// The link that sets a new password, which somebody asked for by
    /// the address.
    Reset {
        /// The address the account signs in by.
        address: String,
        /// The token [`Passwords::reset`](crate::Passwords::reset) takes.
        token: Token,
        /// How long the token lasts from when it was made.
        lasts: Duration,
    },
    /// Somebody asked for an account by an address that signs in to one
    /// already: its holder is told, and whoever asked is told nothing.
    Taken {
        /// The address the account signs in by.
        address: String,
    },
    /// The link that signs its holder in, which somebody asked for by
    /// the address: the mail of [`MagicLinks`](crate::MagicLinks), written.
    SignIn {
        /// The address the link was asked for by.
        address: String,
        /// The mail, the link written into each part of it: boxed, so
        /// that a notice of any kind is as small as one that holds a
        /// token.
        letter: Box<Letter>,
        /// How long the link lasts from when it was made.
        lasts: Duration,
    },
}

impl Notice {
    /// The address it is sent to.
    #[must_use]
    pub fn address(&self) -> &str {
        match self {
            Self::Verify { address, .. }
            | Self::Reset { address, .. }
            | Self::Taken { address }
            | Self::SignIn { address, .. } => address,
        }
    }

    /// The token the application writes into its link, where it is
    /// handed one: none for a notice with no link, and none for a link
    /// that is handed over written, in its [`letter`](Self::letter).
    #[must_use]
    pub const fn token(&self) -> Option<&Token> {
        match self {
            Self::Verify { token, .. } | Self::Reset { token, .. } => Some(token),
            Self::Taken { .. } | Self::SignIn { .. } => None,
        }
    }

    /// The mail it is, where it is handed over written.
    #[must_use]
    pub fn letter(&self) -> Option<&Letter> {
        match self {
            Self::SignIn { letter, .. } => Some(letter.as_ref()),
            Self::Verify { .. } | Self::Reset { .. } | Self::Taken { .. } => None,
        }
    }

    /// Which notice it is, in `snake_case`: `verify`, `reset`, `taken` or
    /// `sign_in`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Verify { .. } => "verify",
            Self::Reset { .. } => "reset",
            Self::Taken { .. } => "taken",
            Self::SignIn { .. } => "sign_in",
        }
    }
}

/// Which notice it is, its address and how long its link lasts, and its
/// token as a [`Token`] shows itself, redacted, or its mail as a
/// [`Letter`] does.
impl fmt::Debug for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("Notice");
        shown.field("kind", &self.kind());
        shown.field("address", &self.address());
        match self {
            Self::Verify { token, lasts, .. } | Self::Reset { token, lasts, .. } => {
                shown.field("token", token).field("lasts", lasts);
            }
            Self::SignIn { letter, lasts, .. } => {
                shown.field("letter", letter).field("lasts", lasts);
            }
            Self::Taken { .. } => {}
        }
        shown.finish()
    }
}

/// The notice was not sent: what a [`Sender`] says of any failure of its
/// own, whose reason is its own to log.
///
/// It holds nothing, as what failed may quote an address or a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Unsent;

impl fmt::Display for Unsent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the notice was not sent")
    }
}

impl std::error::Error for Unsent {}

impl Unsent {
    /// Its kind, in `snake_case`: `unsent`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unsent"
    }
}

lunarlight_port::port! {
    /// What sends a person a [`Notice`]: the port the application implements
    /// over its mail.
    ///
    /// An answer of [`Passwords`](crate::Passwords) says nothing of whether
    /// an address has an account, and a notice goes out only where it has
    /// one. So a sender that takes long to answer says by its time what the
    /// answer does not: one that hands the notice to a queue and answers at
    /// once keeps both alike. A notice it could not send is its own to log,
    /// as the answer is the same either way.
    ///
    /// The method returns `impl Future + Send` and is no `async fn`, so that
    /// a host may move the work to another thread.
    pub trait Sender: Sync {
        /// `notice`, sent to its address.
        ///
        /// # Errors
        ///
        /// [`Unsent`] where it could not be sent.
        fn send(&self, notice: Notice) -> impl Future<Output = Result<(), Unsent>> + Send => send_boxed;
    }

    /// [`Sender`] as a trait object: every `Sender` is one.
    ///
    /// `Sender` returns a future of a type each implementation names, so
    /// it cannot be a `dyn Sender`. This is the same port with the future
    /// boxed, for an application that chooses what it sends with as it
    /// starts. A `dyn DynSender` is a [`Sender`] again, and so are a
    /// reference to one, a `Box` of one and an `Arc` of one.
    pub trait DynSender;
}

/// A [`Sender`] that sends nothing and keeps every notice it is handed,
/// in their order: for a test, which reads the token a link would carry
/// from what was recorded.
///
/// Its `Debug` shows how many it holds and none of them.
#[derive(Default)]
pub struct Recorded {
    held: Mutex<Vec<Notice>>,
    failing: bool,
}

impl Recorded {
    /// A sender that has recorded nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A sender that records each notice and then answers [`Unsent`], as a
    /// mail service does that is down.
    #[must_use]
    pub fn failing() -> Self {
        Self {
            held: Mutex::default(),
            failing: true,
        }
    }

    /// Every notice it was handed, the first first.
    #[must_use]
    pub fn sent(&self) -> Vec<Notice> {
        self.notices().clone()
    }

    /// The notice it was handed last, taken from what it holds; none
    /// where it holds none.
    #[must_use]
    pub fn last(&self) -> Option<Notice> {
        self.notices().pop()
    }

    /// What it holds. A test that panicked while it held the lock left
    /// the notices as they were, so they are read all the same.
    fn notices(&self) -> std::sync::MutexGuard<'_, Vec<Notice>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for Recorded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        f.debug_struct("Recorded")
            .field("held", &held.len())
            .field("failing", &self.failing)
            .finish()
    }
}

impl Sender for Recorded {
    fn send(&self, notice: Notice) -> impl Future<Output = Result<(), Unsent>> + Send {
        self.notices().push(notice);
        let sent = if self.failing { Err(Unsent) } else { Ok(()) };
        std::future::ready(sent)
    }
}
