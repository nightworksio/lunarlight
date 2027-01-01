//! What a cookie holds itself, where no store keeps it: sealed under the
//! application's key, so that the browser that carries it neither reads it
//! nor changes it.
//!
//! A sealed value proves that the application wrote it, for this purpose and
//! this cookie, and nothing else. It does not say that it is the last one the
//! application wrote, or that it was not presented before: a copy is as good
//! as the cookie until the second written in it. What a store would know of
//! that, the types that use this say in their names.

use std::fmt;
use std::time::Duration;

use lunarlight_crypto::{Sealer, Sealing, SharedKey};
use lunarlight_encoding::{decode_base64url, encode_base64url};
use lunarlight_http::SetCookie;
use lunarlight_http::cookie::MOST_BYTES;
use lunarlight_secret::Secret;

use crate::cookie::Jar;
use crate::refused::SignInRefusal;

/// The fewest bytes of a key a value is sealed under: 256 bits, as many as
/// the cipher's.
pub const FEWEST_SEALING_BYTES: usize = 32;

/// What setting the refusal of a key that seals no cookie names.
const KEY: &str = "cookies' sealing key";

/// `key`, where it is long enough to seal under.
///
/// # Errors
///
/// [`SignInRefusal::Setting`] of `what` where it is shorter than
/// [`FEWEST_SEALING_BYTES`].
pub(crate) fn strong(key: SharedKey, what: &'static str) -> Result<SharedKey, SignInRefusal> {
    if key.secret().expose().len() < FEWEST_SEALING_BYTES {
        return Err(SignInRefusal::Setting { what });
    }
    Ok(key)
}

/// The keys cookies are sealed under: the application's, and those it was
/// replaced from.
///
/// A key for cookies may seal other values of the application's as well: each
/// is sealed for a purpose, and opens for no other.
///
/// Replacing the key is the one way every session and every sign-in that no
/// store keeps is ended at once: with the key before named by
/// [`sealed_before`](Self::sealed_before) nobody is signed out, and without
/// it everybody is. A key that leaked is replaced without: whoever has it
/// writes a session of anybody.
///
/// A cookie sealed in the earlier form, which [`Sealer::open_earlier`]
/// reads, is not opened: it is as one that was never set, and whoever
/// carries it signs in again.
#[derive(Clone)]
pub struct CookieKeys {
    key: SharedKey,
    older: Vec<SharedKey>,
}

impl CookieKeys {
    /// Cookies sealed under `key`.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `key` is shorter than
    /// [`FEWEST_SEALING_BYTES`].
    pub fn new(key: SharedKey) -> Result<Self, SignInRefusal> {
        Ok(Self {
            key: strong(key, KEY)?,
            older: Vec::new(),
        })
    }

    /// The same, opening what was sealed under `key` too: for a key that was
    /// replaced, named until the longest a cookie lasts has gone by since.
    /// Nothing is sealed under it.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new) says.
    pub fn sealed_before(mut self, key: SharedKey) -> Result<Self, SignInRefusal> {
        self.older.push(strong(key, KEY)?);
        Ok(self)
    }
}

/// How many keys there are, and none of them.
impl fmt::Debug for CookieKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CookieKeys")
            .field("older", &self.older.len())
            .finish_non_exhaustive()
    }
}

/// What one kind of cookie is sealed as: the keys, the purpose they are
/// derived for, and what a value is bound to, so that one written for another
/// cookie or another provider opens as nothing.
pub(crate) struct Seal<'k> {
    pub(crate) keys: &'k CookieKeys,
    pub(crate) purpose: &'static str,
    pub(crate) bound: String,
    /// What the cookie is called where it is refused.
    pub(crate) what: &'static str,
}

impl Seal<'_> {
    fn sealing(&self) -> Sealing<'_> {
        Sealing::new(self.purpose, self.bound.as_bytes())
    }

    /// The cookie of `jar` that holds `record`, kept by a browser for
    /// `lasts`.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Unrandom`] where nothing could be sealed, and
    /// [`SignInRefusal::Overfull`] where the cookie is longer than a browser
    /// is bound to keep: one that lets it go says nothing of it.
    pub(crate) async fn cookie<S: Sealer + ?Sized>(
        &self,
        sealer: &S,
        jar: &Jar,
        record: &Secret<String>,
        lasts: Duration,
    ) -> Result<SetCookie, SignInRefusal> {
        let plain = record.expose().as_bytes();
        let bytes = sealer.seal(&self.keys.key, self.sealing(), plain).await;
        let bytes = bytes.map_err(|_| SignInRefusal::Unrandom)?;
        let value = Secret::new(encode_base64url(&bytes));
        let cookie = jar.issued(value, lasts, self.what)?;
        if cookie.header().expose().len() > MOST_BYTES {
            return Err(SignInRefusal::Overfull { what: self.what });
        }
        Ok(cookie)
    }

    /// The record the cookie's value `presented` holds; none where it was not
    /// sealed as this under any of the keys, or was changed since.
    ///
    /// One longer than any cookie the application set is not decoded.
    pub(crate) async fn opened<S: Sealer + ?Sized>(
        &self,
        sealer: &S,
        presented: &Secret<String>,
    ) -> Option<Secret<String>> {
        let presented = presented.expose();
        if presented.len() > MOST_BYTES {
            return None;
        }
        let bytes = decode_base64url(presented)?;
        for key in std::iter::once(&self.keys.key).chain(&self.keys.older) {
            if let Ok(opened) = sealer.open(key, self.sealing(), &bytes).await {
                let record = std::str::from_utf8(opened.expose()).ok()?;
                return Some(Secret::new(record.to_owned()));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests;
