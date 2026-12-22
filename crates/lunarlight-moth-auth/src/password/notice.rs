//! What a password's work sends a person, and the port it is sent
//! through.
//!
//! A link that resets a password or verifies an address reaches its
//! person by mail, or by whatever else the application sends with. What
//! is sent, in which words and through which service, is the
//! application's: it is handed a [`Notice`], and writes the token into
//! the link itself.

use std::fmt;
use std::future::Future;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use lunarlight_token::Token;

/// What a person is sent, and at which address.
///
/// A token in it is a [`Token`], which never prints: it leaves through
/// `expose`, where the application writes it into the link. So the
/// `Debug` of a notice, which is written by hand over the token's own,
/// shows its address and its token redacted.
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
}

impl Notice {
    /// The address it is sent to.
    #[must_use]
    pub fn address(&self) -> &str {
        match self {
            Self::Verify { address, .. }
            | Self::Reset { address, .. }
            | Self::Taken { address } => address,
        }
    }

    /// The token its link carries, where it carries one.
    #[must_use]
    pub const fn token(&self) -> Option<&Token> {
        match self {
            Self::Verify { token, .. } | Self::Reset { token, .. } => Some(token),
            Self::Taken { .. } => None,
        }
    }

    /// Which notice it is, in `snake_case`: `verify`, `reset` or `taken`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Verify { .. } => "verify",
            Self::Reset { .. } => "reset",
            Self::Taken { .. } => "taken",
        }
    }
}

/// Which notice it is, its address and how long its token lasts, and its
/// token as a [`Token`] shows itself: redacted.
impl fmt::Debug for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("Notice");
        shown.field("kind", &self.kind());
        shown.field("address", &self.address());
        if let Self::Verify { token, lasts, .. } | Self::Reset { token, lasts, .. } = self {
            shown.field("token", token).field("lasts", lasts);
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
