//! The token itself, which never prints.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;

use crate::error::Error;
use crate::hash::Hash;

/// The random bytes of a token made by [`Token::random`]: 256 bits, written
/// in 43 characters of base64url.
pub const RANDOM_BYTES: usize = 32;

/// A token, which opens what it was made for to whoever holds it.
///
/// It is a [`Secret`]: its `Debug` and `Display` write the redaction and
/// never the token, and it has no `Serialize`. It leaves only through
/// [`expose`](Token::expose), where the caller writes it into the link or
/// the cookie it is sent in. Whoever keeps it keeps its [`Hash`](struct@Hash) instead.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(Secret<String>);

impl Token {
    /// The token `text`, as it was made.
    pub(crate) fn new(text: String) -> Self {
        Self(Secret::new(text))
    }

    /// A token of [`RANDOM_BYTES`] drawn from `random` and nothing else, in
    /// base64url: one that carries no claim, for a caller that keeps its
    /// [`Hash`](struct@Hash) and finds what it opens by that, such as an API token.
    ///
    /// # Errors
    ///
    /// [`Kind::Unrandom`](crate::Kind::Unrandom) where `random` had no
    /// bytes to give: a guessable token is never made in their place.
    pub fn random<R: Random + ?Sized>(random: &R) -> Result<Self, Error> {
        let mut drawn = vec![0; RANDOM_BYTES];
        random.fill(&mut drawn).map_err(Error::random)?;
        // Held as a secret from here, so the bytes are wiped once written.
        let drawn = Secret::<Vec<u8>>::new(drawn);
        Ok(Self::new(URL_SAFE_NO_PAD.encode(drawn.expose())))
    }

    /// The token, to write into the link or the cookie it is sent in.
    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.expose()
    }

    /// The hash its owner keeps in its place.
    #[must_use]
    pub fn hash(&self) -> Hash {
        Hash::of(self.expose())
    }
}

/// The redaction, never the token.
impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Token").field(&self.0).finish()
    }
}

/// The redaction, never the token.
impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

#[cfg(test)]
mod tests;
