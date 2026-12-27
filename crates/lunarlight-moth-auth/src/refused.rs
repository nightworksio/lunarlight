//! A refusal of the engine's, as the application answers it.

use std::fmt;
use std::ops::Deref;

use http::HeaderValue;
use http::header::{RETRY_AFTER, WWW_AUTHENTICATE};
use lunarlight_moth::{Answer, Answered, FeatureRefusal, Refusal};
use lunarlight_signin::SignInRefusal;

/// Why a request is not let in, or a sign-in is not taken, as a handler
/// answers it: the [`SignInRefusal`] of `lunarlight-signin`, with its kind,
/// its status and its words.
///
/// A handler whose error this is hands on every refusal of the engine by
/// `?`, since each converts into one.
#[derive(Clone, PartialEq, Eq)]
pub struct AuthRefusal(pub(crate) SignInRefusal);

impl AuthRefusal {
    /// Its kind, in `snake_case`: what a caller matches on, the engine's.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.0.kind()
    }

    /// The engine's refusal it is.
    #[must_use]
    pub fn into_inner(self) -> SignInRefusal {
        self.0
    }
}

impl From<SignInRefusal> for AuthRefusal {
    fn from(refusal: SignInRefusal) -> Self {
        Self(refusal)
    }
}

impl Deref for AuthRefusal {
    type Target = SignInRefusal;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl fmt::Display for AuthRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// Its kind and its component's reason, as the engine's refusal shows
/// itself.
impl fmt::Debug for AuthRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl std::error::Error for AuthRefusal {}

/// The refusal as the core answers it: its kind, its status, its sentence,
/// its component's reason for the log, its challenge or its `Retry-After`
/// where it has one, and its explanation, the refusal itself kept for an
/// application that names a code for it.
impl From<AuthRefusal> for FeatureRefusal {
    fn from(refusal: AuthRefusal) -> Self {
        let (sentence, explained) = (refusal.sentence(), refusal.explained());
        let [what, means, todo] = refusal.explanation();
        let (kind, status, cause) = (refusal.kind(), refusal.status(), refusal.cause());
        let (challenge, retry_after) = (refusal.challenge(), refusal.retry_after());
        let refused = Self::new(refusal, kind, status).because(cause);
        // One that has no message is told in English whole.
        let refused = match sentence {
            Some(sentence) => refused.saying(sentence, explained),
            None => refused.explained(what, means, todo),
        };
        let challenge = challenge.and_then(|said| HeaderValue::from_str(&said).ok());
        let refused = match challenge {
            Some(challenge) => refused.header(WWW_AUTHENTICATE, challenge),
            None => refused,
        };
        match retry_after {
            Some(seconds) => refused.header(RETRY_AFTER, HeaderValue::from(seconds)),
            None => refused,
        }
    }
}

impl From<AuthRefusal> for Refusal {
    fn from(refusal: AuthRefusal) -> Self {
        Self::from(FeatureRefusal::from(refusal))
    }
}

/// A refusal answers through the application's pipeline, as each of the
/// core's does: as a problem document of the type `about:blank`, or under
/// the code the application names for it with `App::codes`, which keeps
/// the status the code is declared with; with its challenge, where it has
/// one; and with a line in the log that names its kind, its sentence and
/// its component's reason.
impl Answer for AuthRefusal {
    fn answer(self) -> Answered {
        FeatureRefusal::from(self).answer()
    }
}

#[cfg(test)]
mod tests;
