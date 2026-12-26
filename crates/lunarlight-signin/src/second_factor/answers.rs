//! What a second factor's work answers: a step of a sign-in, a sign-in
//! confirmed, and an app enrolled.

use std::fmt;

use http::Response;
use lunarlight_http::SetCookie;
use lunarlight_secret::Secret;

use super::recovery::RecoveryCodes;
use crate::cookie;
use crate::refused::SignInRefusal;
use crate::session::Started;

/// What follows a first factor that held.
#[derive(Debug, Clone)]
pub enum SignInStep {
    /// The account has no second factor, and its holder is signed in.
    SignedIn(Box<Started>),
    /// The account has one: its holder is asked for a code, and is not
    /// signed in.
    Half(HalfSignedIn),
}

impl SignInStep {
    /// `response`, setting the cookie of the session or of the half
    /// sign-in.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`], which no cookie this crate makes is.
    pub fn set<B>(&self, response: &mut Response<B>) -> Result<(), SignInRefusal> {
        match self {
            Self::SignedIn(started) => started.set(response),
            Self::Half(half) => cookie::set(response, &half.cookie, "flow's cookie"),
        }
    }
}

/// A half sign-in begun: its cookie, which opens no route that asks for a
/// session. Its `Debug` shows nothing of it.
#[derive(Clone)]
pub struct HalfSignedIn {
    pub(super) cookie: SetCookie,
}

impl HalfSignedIn {
    /// The cookie that names it, which the answer to the first factor sets.
    #[must_use]
    pub const fn cookie(&self) -> &SetCookie {
        &self.cookie
    }
}

impl fmt::Debug for HalfSignedIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HalfSignedIn").finish_non_exhaustive()
    }
}

/// A sign-in whose second factor held.
#[derive(Debug, Clone)]
pub struct FactorHeld {
    pub(super) started: Started,
    pub(super) cleared: SetCookie,
    pub(super) recovery_left: usize,
}

impl FactorHeld {
    /// The session begun.
    #[must_use]
    pub const fn started(&self) -> &Started {
        &self.started
    }

    /// The cookie that takes the half sign-in's name away from the browser.
    #[must_use]
    pub const fn cleared(&self) -> &SetCookie {
        &self.cleared
    }

    /// How many recovery codes the person has left: for the page to say
    /// after one was used, and to ask for new ones where few are.
    #[must_use]
    pub const fn recovery_left(&self) -> usize {
        self.recovery_left
    }

    /// `response`, setting the session's cookie and taking the half
    /// sign-in's away.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`], which no cookie this crate makes is.
    pub fn set<B>(&self, response: &mut Response<B>) -> Result<(), SignInRefusal> {
        self.started.set(response)?;
        cookie::set(response, &self.cleared, "flow's cookie")
    }
}

/// An authenticator app being enrolled: the secret, shown this once.
#[derive(Debug, Clone)]
pub struct Enrolling {
    pub(super) secret: Secret<String>,
    pub(super) uri: Secret<String>,
}

impl Enrolling {
    /// The secret in base32, for a person to type.
    #[must_use]
    pub const fn secret(&self) -> &Secret<String> {
        &self.secret
    }

    /// The `otpauth://` address an app reads the secret from, for the page
    /// to draw as a QR code. It is drawn by the application or in the
    /// browser, and by no other service, which would hold the secret.
    #[must_use]
    pub const fn uri(&self) -> &Secret<String> {
        &self.uri
    }
}

/// An authenticator app enrolled.
#[derive(Debug, Clone)]
pub struct Enrolled {
    pub(super) started: Started,
    pub(super) codes: RecoveryCodes,
}

impl Enrolled {
    /// The session, begun again under a new id, whose cookie the answer
    /// sets.
    #[must_use]
    pub const fn started(&self) -> &Started {
        &self.started
    }

    /// The recovery codes, shown this once.
    #[must_use]
    pub const fn codes(&self) -> &RecoveryCodes {
        &self.codes
    }
}

/// The second factor an account has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactorKept {
    pub(super) recovery_left: usize,
    pub(super) app_off: bool,
}

impl FactorKept {
    /// How many recovery codes are left.
    #[must_use]
    pub const fn recovery_left(&self) -> usize {
        self.recovery_left
    }

    /// Whether the app's codes are taken no more, as
    /// [`MOST_WRONG`](crate::MOST_WRONG) in a
    /// row were wrong. Enrolling an app again, or a recovery code, turns
    /// them on.
    #[must_use]
    pub const fn app_off(&self) -> bool {
        self.app_off
    }
}
