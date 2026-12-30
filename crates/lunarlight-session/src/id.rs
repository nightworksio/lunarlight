//! A session's id, which the browser holds, and the key it is kept under,
//! which the store holds; and the token its forms carry.

use std::fmt;

use lunarlight_crypto::{DIGEST_LENGTH, Digest};
use lunarlight_encoding::{decode_hex_lower_into, encode_base64url};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;

use crate::error::{Error, Kind};
use crate::site::Form;

/// The random bytes of a session's id: 256 bits, written in 43 characters
/// of base64url, so an id is guessed by no one and its key cannot be
/// worked back to it.
pub const ID_BYTES: usize = 32;

/// How a kept key is written before its hex digits.
pub const KEY_PREFIX: &str = "sha256:";

/// A session's id, as the cookie carries it: [`ID_BYTES`] random bytes in
/// base64url, and nothing else, so there is nothing in it to read or to
/// forge, and a session is ended by removing its key from the store.
///
/// It never prints, and leaves only through [`expose`](SessionId::expose),
/// where the caller writes it into the cookie.
#[derive(Clone, PartialEq, Eq)]
pub struct SessionId(Secret<String>);

impl SessionId {
    /// A new id, its bytes drawn from `random`: one is drawn at every
    /// sign-in and at every change of the session's rights, and nothing a
    /// browser presents is ever taken as one.
    ///
    /// # Errors
    ///
    /// [`Kind::Unrandom`] where `random` had no bytes to give: no guessable
    /// id is made in their place.
    pub fn draw<R: Random + ?Sized>(random: &R) -> Result<Self, Error> {
        drawn(random).map(Self)
    }

    /// The id, to write into the cookie.
    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.expose()
    }

    /// The key the store keeps the session under.
    #[must_use]
    pub fn key(&self) -> SessionKey {
        SessionKey::of(self.expose())
    }
}

/// The redaction, never the id.
impl fmt::Debug for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SessionId").field(&self.0).finish()
    }
}

/// The redaction, never the id.
impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// The token a session's forms carry: [`ID_BYTES`] random bytes in
/// base64url, drawn as an id is and apart from it, which a request that
/// says nothing of where it was sent from carries back, in a form's hidden
/// field or a header a page's script sends.
///
/// It is no id, and names no session: it is written into the session's
/// record and into its pages, and [`form`](FormToken::form) holds a request
/// to it. It never prints, and leaves only through
/// [`expose`](FormToken::expose), where the caller writes it into the
/// record or a page.
#[derive(Clone, PartialEq, Eq)]
pub struct FormToken(Secret<String>);

impl FormToken {
    /// A new token, its bytes drawn from `random`, at the session's
    /// beginning and wherever its id is drawn anew.
    ///
    /// # Errors
    ///
    /// [`Kind::Unrandom`] where `random` had no bytes to give: no guessable
    /// token is made in their place.
    pub fn draw<R: Random + ?Sized>(random: &R) -> Result<Self, Error> {
        drawn(random).map(Self)
    }

    /// The token a session's record keeps, as the store gave it back. An
    /// empty one is none, and [`Form::holds`] holds no request to it.
    #[must_use]
    pub fn kept(token: String) -> Self {
        Self(Secret::new(token))
    }

    /// The token, to write into the session's record or a page.
    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.expose()
    }

    /// The token, and the one a request carried back, where it carried
    /// one, for [`CrossSite::check`](crate::CrossSite::check).
    #[must_use]
    pub const fn form<'a>(&'a self, presented: Option<&'a str>) -> Form<'a> {
        Form::new(&self.0, presented)
    }
}

/// The redaction, never the token.
impl fmt::Debug for FormToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("FormToken").field(&self.0).finish()
    }
}

/// The redaction, never the token.
impl fmt::Display for FormToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// [`ID_BYTES`] bytes drawn from `random`, in base64url.
fn drawn<R: Random + ?Sized>(random: &R) -> Result<Secret<String>, Error> {
    let mut drawn = vec![0; ID_BYTES];
    random.fill(&mut drawn).map_err(Error::random)?;
    // Held as a secret from here, so the bytes are wiped once written.
    let drawn = Secret::<Vec<u8>>::new(drawn);
    Ok(Secret::new(encode_base64url(drawn.expose())))
}

/// The key a session is kept under: the SHA-256 of its id, written
/// [`KEY_PREFIX`] and 64 lowercase hex digits.
///
/// A copy of the store, or a log of its keys, names no session a browser
/// could present, since an id of 256 random bits cannot be worked back from
/// its hash. It prints as it is written: it is no credential. Two are equal
/// where their digests are, compared whatever their first difference.
#[derive(Clone, Copy, Eq)]
pub struct SessionKey(Digest);

impl SessionKey {
    /// The key of the id `presented`, as a cookie carried it: the SHA-256
    /// of its UTF-8, whatever it is, so an id the store does not hold is
    /// looked up and found missing, and never begun.
    #[must_use]
    pub fn of(presented: &str) -> Self {
        Self(Digest::of(presented))
    }

    /// The key `written` names, as [`Display`](fmt::Display) writes one.
    ///
    /// # Errors
    ///
    /// [`Kind::BadKey`] where it is not [`KEY_PREFIX`] and 64 lowercase hex
    /// digits: one in capitals is refused, so a key has one spelling.
    pub fn read(written: &str) -> Result<Self, Error> {
        let mut digest = [0; DIGEST_LENGTH];
        written
            .strip_prefix(KEY_PREFIX)
            .filter(|hex| hex.len() == 2 * DIGEST_LENGTH)
            .and_then(|hex| decode_hex_lower_into(hex, &mut digest))
            .ok_or(Error::new(Kind::BadKey))?;
        Ok(Self(Digest::from_bytes(digest)))
    }

    /// Its 64 lowercase hex digits, without the prefix, as a store that
    /// names its own keys keeps them.
    #[must_use]
    pub fn hex(&self) -> String {
        self.0.hex()
    }
}

impl PartialEq for SessionKey {
    fn eq(&self, other: &Self) -> bool {
        lunarlight_secret::same(self.0.as_bytes(), other.0.as_bytes())
    }
}

/// [`KEY_PREFIX`] and its 64 lowercase hex digits, as it is kept.
impl fmt::Display for SessionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{KEY_PREFIX}{}", self.hex())
    }
}

/// As it is kept, in a tuple of its type's name.
impl fmt::Debug for SessionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SessionKey({self})")
    }
}

#[cfg(test)]
mod tests;
