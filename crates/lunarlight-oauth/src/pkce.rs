//! The secrets a client keeps while a browser is away: the PKCE verifier
//! and the state.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use sha2::{Digest as _, Sha256};
use zeroize::Zeroize as _;

use crate::error::{Error, Reason};

/// The bytes a verifier and a state are drawn from: 32, as RFC 7636 asks
/// of a verifier in section 4.1, which base64url writes as 43 characters.
pub const DRAWN_BYTES: usize = 32;

/// The fewest characters of a verifier (RFC 7636, section 4.1).
const FEWEST: usize = 43;

/// The most characters of a verifier (RFC 7636, section 4.1).
pub const MOST_VERIFIER_CHARS: usize = 128;

/// The most characters of a state. RFC 6749 sets none; one longer than
/// this is no nonce but something carried through the browser, which
/// belongs in the client's own session.
pub const MOST_STATE_CHARS: usize = 512;

/// The proof key a client keeps for one authorization code (RFC 7636): it
/// sends the [`challenge`](Self::challenge) with the browser, and the
/// verifier itself with the code, so a code that was intercepted cannot be
/// exchanged by whoever intercepted it.
///
/// It is a secret until the code is exchanged, and is shown as one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verifier(Secret<String>);

impl Verifier {
    /// A verifier of [`DRAWN_BYTES`] drawn from `random`.
    ///
    /// # Errors
    ///
    /// [`Reason::Unrandom`] where `random` has no bytes to give.
    pub fn drawn<R: Random + ?Sized>(random: &R) -> Result<Self, Error> {
        let mut bytes = drawn(random)?;
        let drawn = Self::from_bytes(&bytes);
        bytes.zeroize();
        Ok(drawn)
    }

    /// The verifier that writes `bytes` in base64url, as RFC 7636 asks in
    /// section 4.1.
    #[must_use]
    pub fn from_bytes(bytes: &[u8; DRAWN_BYTES]) -> Self {
        Self(Secret::new(URL_SAFE_NO_PAD.encode(bytes)))
    }

    /// `text`, as a verifier.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`] where it is shorter than 43 or longer than
    /// [`MOST_VERIFIER_CHARS`] characters, or holds a character other than
    /// an ASCII letter, a digit, `-`, `.`, `_` or `~`.
    pub fn new(text: Secret<String>) -> Result<Self, Error> {
        let written = text.expose();
        let unreserved = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
        if (FEWEST..=MOST_VERIFIER_CHARS).contains(&written.len())
            && written.bytes().all(unreserved)
        {
            Ok(Self(text))
        } else {
            Err(Error::new(Reason::Setting))
        }
    }

    /// The challenge sent with the browser: the SHA-256 of the verifier in
    /// base64url, for the method `S256`. The method `plain`, which sends the
    /// verifier itself, is not made here: it protects nothing a challenge
    /// does not.
    #[must_use]
    pub fn challenge(&self) -> String {
        URL_SAFE_NO_PAD.encode(Sha256::digest(self.0.expose().as_bytes()))
    }

    /// The verifier, for the token request that exchanges the code.
    #[must_use]
    pub const fn secret(&self) -> &Secret<String> {
        &self.0
    }
}

/// The value a client sends with a browser and expects it back with, so
/// that an answer it did not ask for is refused (RFC 6749, section 10.12).
///
/// It is compared in time that does not depend on where two differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State(Secret<String>);

impl State {
    /// A state of [`DRAWN_BYTES`] drawn from `random`, in base64url.
    ///
    /// # Errors
    ///
    /// [`Reason::Unrandom`] where `random` has no bytes to give.
    pub fn drawn<R: Random + ?Sized>(random: &R) -> Result<Self, Error> {
        let mut bytes = drawn(random)?;
        let drawn = Self::from_bytes(&bytes);
        bytes.zeroize();
        Ok(drawn)
    }

    /// The state that writes `bytes` in base64url.
    #[must_use]
    pub fn from_bytes(bytes: &[u8; DRAWN_BYTES]) -> Self {
        Self(Secret::new(URL_SAFE_NO_PAD.encode(bytes)))
    }

    /// `text`, as a state: one the client keeps for itself.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`] where it is empty, longer than
    /// [`MOST_STATE_CHARS`], or holds a character outside printable ASCII
    /// and the space (RFC 6749, appendix A.5).
    pub fn new(text: Secret<String>) -> Result<Self, Error> {
        let written = text.expose();
        if (1..=MOST_STATE_CHARS).contains(&written.len())
            && written.bytes().all(|byte| (b' '..=b'~').contains(&byte))
        {
            Ok(Self(text))
        } else {
            Err(Error::new(Reason::Setting))
        }
    }

    /// The state, for the URL it is sent in.
    #[must_use]
    pub const fn secret(&self) -> &Secret<String> {
        &self.0
    }

    /// Whether `returned` is this state.
    pub(crate) fn is(&self, returned: &str) -> bool {
        self.0 == Secret::new(returned.to_owned())
    }
}

/// [`DRAWN_BYTES`] from `random`.
fn drawn<R: Random + ?Sized>(random: &R) -> Result<[u8; DRAWN_BYTES], Error> {
    let mut bytes = [0_u8; DRAWN_BYTES];
    random.fill(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests;
