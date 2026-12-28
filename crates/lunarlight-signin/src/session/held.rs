//! A session as a request carries it, whichever way it is kept.

use std::fmt;
use std::time::Duration;

use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_secret::Secret;
use lunarlight_session::FormToken;

use crate::refused::SignInRefusal;

/// What setting the refusal of a session no store keeps names, where the
/// store is asked of it.
const UNKEPT: &str = "session, which its cookie alone holds";

/// A session a request carries, as the store keeps it, or as its own cookie
/// holds it where [`IrrevocableSessions`](crate::IrrevocableSessions) began
/// it: whose it is, its form's token, and when it was begun and last used.
///
/// Its `Debug` shows its subject and its times, which are the
/// application's ids and no secret, and neither its key, its token nor what
/// the application had its cookie hold.
#[derive(Clone, PartialEq, Eq)]
pub struct Session {
    /// Where the store keeps it; empty for one its cookie alone holds.
    pub(super) key: Vec<String>,
    pub(super) subject: String,
    pub(super) csrf: FormToken,
    pub(super) epoch: i64,
    pub(super) created: i64,
    pub(super) seen: i64,
    pub(super) holds: Option<Secret<String>>,
}

impl Session {
    /// Whose it is: the application's id of whoever signed in.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// The token its forms carry, which a request that says nothing of
    /// where it was sent from has to carry back: written into a form's
    /// hidden field, or a header a page's script sends.
    #[must_use]
    pub const fn csrf(&self) -> &FormToken {
        &self.csrf
    }

    /// What the application had the session's cookie hold beside its subject,
    /// as [`IrrevocableSessions::start`](crate::IrrevocableSessions::start)
    /// was handed it; none for a session the store keeps, whose application
    /// keeps what it knows of a subject there too.
    #[must_use]
    pub const fn holds(&self) -> Option<&Secret<String>> {
        self.holds.as_ref()
    }

    /// Where the store keeps it.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] for a session its cookie alone holds: no
    /// store ends it, begins it again or says that it stands, and an answer
    /// that it did would be believed.
    pub(crate) fn kept_at(&self) -> Result<&[String], SignInRefusal> {
        if self.key.is_empty() {
            return Err(SignInRefusal::Setting { what: UNKEPT });
        }
        Ok(&self.key)
    }

    /// The number of its subject's sessions it was begun under, as
    /// [`Sessions::under`](crate::Sessions::under) reads it: what an access
    /// key made in it keeps, to end with it.
    #[cfg(feature = "access-key")]
    pub(crate) const fn under(&self) -> i64 {
        self.epoch
    }

    /// When it was begun, at sign-in, in seconds since 1970.
    #[must_use]
    pub const fn created(&self) -> i64 {
        self.created
    }

    /// That its holder signed in less than `within` ago, by the time `clock`
    /// reads: for a change to what their account is proven by, or to where
    /// they are reached, which a session somebody else took is not to make
    /// (OWASP's ASVS 5.0, 7.5.1).
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NotFresh`] where they did not.
    pub fn signed_in_within<C>(&self, clock: &C, within: Duration) -> Result<(), SignInRefusal>
    where
        C: Clock + ?Sized,
    {
        let since = whole_second(clock.now()).saturating_sub(self.created);
        if since < whole_seconds(within) {
            Ok(())
        } else {
            Err(SignInRefusal::NotFresh)
        }
    }

    /// When it was last written as used, in seconds since 1970.
    #[must_use]
    pub const fn seen(&self) -> i64 {
        self.seen
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("subject", &self.subject)
            .field("created", &self.created)
            .field("seen", &self.seen)
            .finish_non_exhaustive()
    }
}
