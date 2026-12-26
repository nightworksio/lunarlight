//! Who proved who they are, and since when it counts.
//!
//! A password reset ends every session of its account. A sign-in that was
//! judged before the reset and begins its session after it would outlive the
//! reset, whatever was reset then: the password it was judged by is the old
//! one. So the number a subject's sessions are begun under is read before
//! anything of them is judged, and goes along to the session, which is ended
//! by whatever moved the number on since.
//!
//! The types carry it. [`Proving`] is a subject about to be judged, the
//! number read; [`Proven`] is one who was, which a sign-in made of a
//! [`Proving`]; and no session is begun for anything else.

/// A subject about to prove who they are, as
/// [`Sessions::proving`](crate::Sessions::proving) answers it: the number of
/// their sessions is read, and nothing of them is judged yet.
///
/// Whatever is judged of them is read after it. A passkey's record or a
/// provider's account the application found them by is read again, where the
/// application takes such things away as it ends their sessions: one read
/// before may be gone.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "nobody has proved anything by it yet"]
pub struct Proving {
    proven: Proven,
    ended: Option<i64>,
}

impl Proving {
    /// `subject`, whose sessions are begun under `epoch` and were last all
    /// ended in the second `ended`, where they were.
    pub(crate) fn new(subject: &str, epoch: i64, ended: Option<i64>) -> Self {
        Self {
            proven: Proven::new(subject.to_owned(), epoch),
            ended,
        }
    }

    /// Whose it is: the application's id.
    #[must_use]
    pub fn subject(&self) -> &str {
        self.proven.subject()
    }

    /// The second their sessions were last all ended in, for what says when
    /// it was made.
    pub(crate) const fn ended(&self) -> Option<i64> {
        self.ended
    }

    /// The same, who proved it: for a sign-in this crate does not judge, once
    /// the application did, such as a person a provider signed in, or whoever
    /// just made the account.
    ///
    /// It says that everything that was asked of them held, but for a second
    /// factor. [`Passwords::prove`](crate::Passwords::prove),
    /// [`MagicLinks::prove`](crate::MagicLinks::prove) and
    /// [`Passkeys::finish_authentication`](crate::Passkeys::finish_authentication)
    /// say so themselves.
    pub fn held(self) -> Proven {
        self.proven
    }
}

/// A subject who proved who they are: what
/// [`Sessions::start`](crate::Sessions::start) and
/// [`SecondFactor::begin`](crate::SecondFactor::begin) begin a sign-in for,
/// and nobody else.
///
/// A session begun for them is ended by whatever ended their sessions since
/// they began to prove it, a password reset among them.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "nobody is signed in by it"]
pub struct Proven {
    subject: String,
    epoch: i64,
}

impl Proven {
    /// `subject`, judged since their sessions were begun under `epoch`.
    pub(crate) const fn new(subject: String, epoch: i64) -> Self {
        Self { subject, epoch }
    }

    /// Whose it is: the application's id.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// The number a session of theirs is begun under.
    pub(crate) const fn epoch(&self) -> i64 {
        self.epoch
    }
}
